use crate::{
    cli::CountMode,
    config::Config,
    node::Node,
};
use anyhow::Result;
use ignore::{
    DirEntry, ParallelVisitor, ParallelVisitorBuilder, WalkBuilder, WalkState,
    overrides::OverrideBuilder,
};
use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Mutex;

const INSPECT_LEN: usize = 1024;
const COUNT_BUFFER_SIZE: usize = 64 * 1024 + 4;

/// Package-manager lockfiles excluded only by the --ai preset.
const GENERATED_EXACT_NAMES: &[&str] = &[
    "Cargo.lock",
    "package-lock.json",
    "pnpm-lock.yaml",
    "yarn.lock",
    "bun.lock",
    "bun.lockb",
    "composer.lock",
    "Gemfile.lock",
    "Pipfile.lock",
    "poetry.lock",
    "uv.lock",
    "go.sum",
    "flake.lock",
    "packages.lock.json",
];

/// Exact basename match: `my-Cargo.lock` and `Cargo.lock.bak` stay, directories keep their name.
fn is_generated_lockfile(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| GENERATED_EXACT_NAMES.contains(&name))
}

pub fn walk(config: &Config) -> Result<Vec<Node>> {
    let mut builder = WalkBuilder::new(&config.root);
    builder.hidden(!config.include_hidden);

    if let Some(depth) = config.depth {
        builder.max_depth(Some(depth));
    }

    if config.use_gitignore {
        builder.git_ignore(true).git_global(true).git_exclude(true);
    } else {
        builder
            .git_ignore(false)
            .git_global(false)
            .git_exclude(false);
    }

    if !config.exclude_patterns.is_empty() {
        let mut overrides = OverrideBuilder::new(&config.root);
        for pattern in &config.exclude_patterns {
            overrides.add(&format!("!{}", pattern))?;
        }
        builder.overrides(overrides.build()?);
    }

    // Depth-limited walks are usually shallow/small; avoid worker startup overhead there.
    if config.depth.is_some() {
        let mut nodes = Vec::new();
        let mut buffer = count_buffer(config);
        for entry in builder.build() {
            let entry = entry?;
            collect_entry(&entry, config, &mut buffer, &mut nodes);
        }
        return Ok(nodes);
    }

    let nodes = Mutex::new(Vec::new());
    let error = Mutex::new(None);

    // Workers append to per-thread buffers merged at drop; tree::build orders children deterministically.
    let mut worker_builder = WorkerBuilder {
        config,
        shared: &nodes,
        error: &error,
    };
    builder.build_parallel().visit(&mut worker_builder);

    let error = match error.into_inner() {
        Ok(error) => error,
        Err(poisoned) => poisoned.into_inner(),
    };
    if let Some(error) = error {
        return Err(error);
    }
    let nodes = match nodes.into_inner() {
        Ok(nodes) => nodes,
        Err(poisoned) => poisoned.into_inner(),
    };
    Ok(nodes)
}

fn count_buffer(config: &Config) -> Vec<u8> {
    if config.count == Some(CountMode::Lines) {
        vec![0u8; COUNT_BUFFER_SIZE]
    } else {
        Vec::new()
    }
}

fn collect_entry(entry: &DirEntry, config: &Config, buffer: &mut [u8], nodes: &mut Vec<Node>) {
    let path = entry.path();
    if path == config.root {
        return;
    }

    let is_dir = entry.file_type().map(|f| f.is_dir()).unwrap_or(false);

    // Applies on every walk path (parallel, depth-limited, --no-git) since it bypasses overrides.
    if config.exclude_generated && !is_dir && is_generated_lockfile(path) {
        return;
    }

    let mut node = Node {
        path: path.to_path_buf(),
        is_dir,
        is_binary_or_image: false,
        line_count: 0,
        byte_count: 0,
    };

    if !is_dir
        && let Some(mode) = config.count
    {
        match mode {
            CountMode::Bytes => {
                node.byte_count = file_len(entry, path);
            }
            CountMode::Lines => {
                node.byte_count = file_len(entry, path);
                if is_image_extension(path) {
                    node.is_binary_or_image = true;
                } else if let Ok(mut file) = File::open(path) {
                    match count_lines_streaming(&mut file, buffer) {
                        Some(lines) => node.line_count = lines,
                        None => node.is_binary_or_image = true,
                    }
                }
            }
        }
    }

    nodes.push(node);
}

struct WorkerBuilder<'a> {
    config: &'a Config,
    shared: &'a Mutex<Vec<Node>>,
    error: &'a Mutex<Option<anyhow::Error>>,
}

impl<'a> ParallelVisitorBuilder<'a> for WorkerBuilder<'a> {
    fn build(&mut self) -> Box<dyn ParallelVisitor + 'a> {
        Box::new(Worker {
            config: self.config,
            nodes: Vec::new(),
            shared: self.shared,
            error: self.error,
            buffer: count_buffer(self.config),
        })
    }
}

struct Worker<'a> {
    config: &'a Config,
    nodes: Vec<Node>,
    shared: &'a Mutex<Vec<Node>>,
    error: &'a Mutex<Option<anyhow::Error>>,
    buffer: Vec<u8>,
}

impl ParallelVisitor for Worker<'_> {
    fn visit(&mut self, result: std::result::Result<DirEntry, ignore::Error>) -> WalkState {
        let entry = match result {
            Ok(entry) => entry,
            Err(err) => {
                let mut slot = match self.error.lock() {
                    Ok(slot) => slot,
                    Err(poisoned) => poisoned.into_inner(),
                };
                // shortcut: parallel traversal keeps whichever error worker observes first.
                if slot.is_none() {
                    *slot = Some(err.into());
                }
                return WalkState::Quit;
            }
        };
        collect_entry(&entry, self.config, &mut self.buffer, &mut self.nodes);
        WalkState::Continue
    }
}

impl Drop for Worker<'_> {
    fn drop(&mut self) {
        if self.nodes.is_empty() {
            return;
        }
        let mut all = match self.shared.lock() {
            Ok(all) => all,
            Err(poisoned) => poisoned.into_inner(),
        };
        all.append(&mut self.nodes);
    }
}

/// Returns the target file's length using walkdir's cached Windows metadata when possible.
fn file_len(entry: &ignore::DirEntry, path: &Path) -> u64 {
    if entry.path_is_symlink() {
        std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
    } else {
        entry.metadata().map(|m| m.len()).unwrap_or(0)
    }
}

/// Streams an opened file in chunks; `None` matches the old read_to_string path marking it binary
/// (NUL in the first 1024 bytes, invalid UTF-8, or a read error).
fn count_lines_streaming(file: &mut File, buf: &mut [u8]) -> Option<usize> {
    let first = file.read(&mut buf[..INSPECT_LEN]).ok()?;
    if buf[..first].contains(&0) {
        return None;
    }

    let mut lines = 0usize;
    let mut last_byte = None;
    let mut saw_any = false;
    let mut carry = feed_chunk(
        buf,
        0,
        first,
        &mut lines,
        &mut last_byte,
        &mut saw_any,
    )?;

    loop {
        let read = match file.read(&mut buf[carry..]) {
            Ok(0) => break,
            Ok(n) => n,
            Err(_) => return None,
        };
        carry = feed_chunk(
            buf,
            carry,
            read,
            &mut lines,
            &mut last_byte,
            &mut saw_any,
        )?;
    }

    // A leftover suffix means the file ended mid-UTF-8 sequence, matching read_to_string failure.
    if carry != 0 {
        return None;
    }
    if !saw_any {
        return Some(0);
    }
    if last_byte != Some(b'\n') {
        lines += 1;
    }
    Some(lines)
}

/// Counts newlines in the newly read bytes and validates UTF-8, carrying a partial tail forward.
fn feed_chunk(
    buf: &mut [u8],
    carry: usize,
    new_len: usize,
    lines: &mut usize,
    last_byte: &mut Option<u8>,
    saw_any: &mut bool,
) -> Option<usize> {
    if new_len > 0 {
        *saw_any = true;
        *last_byte = Some(buf[carry + new_len - 1]);
        *lines += buf[carry..carry + new_len]
            .iter()
            .filter(|&&b| b == b'\n')
            .count();
    }

    let total = carry + new_len;
    match std::str::from_utf8(&buf[..total]) {
        Ok(_) => Some(0),
        Err(err) if err.error_len().is_none() => {
            let valid = err.valid_up_to();
            let remaining = total - valid;
            buf.copy_within(valid..total, 0);
            Some(remaining)
        }
        Err(_) => None,
    }
}

fn is_image_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    [
        "png", "jpg", "jpeg", "gif", "webp", "bmp", "ico", "svg", "tiff", "avif",
    ]
    .iter()
    .any(|image_ext| ext.eq_ignore_ascii_case(image_ext))
}
