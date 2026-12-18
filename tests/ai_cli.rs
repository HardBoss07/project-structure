use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

const LOCKFILES: &[&str] = &[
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

struct Fixture(PathBuf);

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fixture(with_lockfiles: bool) -> io::Result<Fixture> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "project-structure-ai-test-{}-{}",
        std::process::id(),
        stamp
    ));
    fs::create_dir_all(dir.join("sub"))?;
    fs::create_dir_all(dir.join(".git"))?;
    fs::create_dir_all(dir.join("lockdir").join("Cargo.lock"))?;
    fs::write(dir.join("oneline.txt"), b"hello")?;
    fs::write(dir.join("sub").join("nested.rs"), b"fn main() {}\n")?;
    fs::write(
        dir.join("lockdir").join("Cargo.lock").join("inner.txt"),
        b"inner\n",
    )?;
    fs::write(dir.join("ignored.txt"), b"ignored\n")?;
    fs::write(dir.join(".gitignore"), b"ignored.txt\n")?;
    fs::write(dir.join(".hidden.txt"), b"hidden\n")?;
    fs::write(dir.join("drop.tmp"), b"drop\n")?;
    fs::write(dir.join("my-Cargo.lock"), b"lookalike\n")?;
    fs::write(dir.join("Cargo.lock.bak"), b"lookalike\n")?;

    if with_lockfiles {
        for name in LOCKFILES {
            fs::write(dir.join(name), b"lock\n")?;
            fs::write(dir.join("sub").join(name), b"lock\n")?;
        }
    }

    Ok(Fixture(dir))
}

fn run(args: &[&str]) -> io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_project-structure"))
        .args(args)
        .output()
}

fn path_str(path: &Path) -> io::Result<&str> {
    path.to_str()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "non-UTF-8 temp path"))
}

fn stdout_text(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Rendered file entries look like `├ name (count)`; directories render as `name/`.
fn has_entry(output: &str, name: &str) -> bool {
    output.contains(&format!(" {name} ("))
}

#[test]
fn ai_flag_position_is_identical() -> io::Result<()> {
    let fixture = fixture(false)?;
    let path = path_str(&fixture.0)?;

    let after = run(&[path, "--ai"])?;
    let before = run(&["--ai", path])?;
    assert!(after.status.success());
    assert!(before.status.success());
    assert_eq!(after.stdout, before.stdout);
    Ok(())
}

#[test]
fn ai_matches_lines_and_compact_with_unicode_connectors() -> io::Result<()> {
    let fixture = fixture(false)?;
    let path = path_str(&fixture.0)?;

    let ai = run(&[path, "--ai"])?;
    let explicit = run(&["-c", "lines", "-m", "compact", path])?;
    assert!(ai.status.success());
    assert!(explicit.status.success());
    assert_eq!(ai.stdout, explicit.stdout);

    let text = stdout_text(&ai);
    assert!(text.contains("oneline.txt (1 line)"), "{text}");
    assert!(text.contains("├ ") && text.contains("└ "), "{text}");
    assert!(!text.contains("+-- "), "{text}");
    assert!(!text.contains("\\-- "), "{text}");
    Ok(())
}

#[test]
fn ai_excludes_every_lockfile_at_root_and_nested_depth() -> io::Result<()> {
    let fixture = fixture(true)?;
    let path = path_str(&fixture.0)?;

    let ai = run(&[path, "--ai"])?;
    assert!(ai.status.success());
    let text = stdout_text(&ai);

    for name in LOCKFILES {
        assert!(!has_entry(&text, name), "{name} should be excluded\n{text}");
    }

    // Traversal still reached nested and lock-named directories.
    assert!(has_entry(&text, "nested.rs"), "{text}");
    assert!(has_entry(&text, "inner.txt"), "{text}");
    assert!(has_entry(&text, "Cargo.lock/"), "{text}");

    // Exact-name matching keeps lookalikes.
    assert!(has_entry(&text, "my-Cargo.lock"), "{text}");
    assert!(has_entry(&text, "Cargo.lock.bak"), "{text}");
    Ok(())
}

#[test]
fn default_run_without_ai_still_includes_lockfiles() -> io::Result<()> {
    let fixture = fixture(true)?;
    let path = path_str(&fixture.0)?;

    let out = run(&["-c", "lines", "-m", "compact", path])?;
    assert!(out.status.success());
    let text = stdout_text(&out);

    assert!(text.matches(" Cargo.lock (").count() >= 2, "{text}");
    assert!(has_entry(&text, "package-lock.json"), "{text}");
    assert!(has_entry(&text, "go.sum"), "{text}");
    Ok(())
}

#[test]
fn ai_respects_explicit_overrides() -> io::Result<()> {
    let fixture = fixture(true)?;
    let path = path_str(&fixture.0)?;

    let bytes = run(&["--ai", "-c", "bytes", path])?;
    assert!(bytes.status.success());
    let text = stdout_text(&bytes);
    assert!(text.contains("oneline.txt (5 bytes)"), "{text}");

    let ascii = run(&["--ai", "-m", "ascii", path])?;
    assert!(ascii.status.success());
    let text = stdout_text(&ascii);
    assert!(text.contains("+-- "), "{text}");

    let excluded = run(&["--ai", "--exclude", "*.tmp", path])?;
    assert!(excluded.status.success());
    let text = stdout_text(&excluded);
    assert!(!has_entry(&text, "drop.tmp"), "{text}");
    assert!(has_entry(&text, "oneline.txt"), "{text}");
    assert!(!has_entry(&text, "Cargo.lock"), "{text}");

    let depth = run(&["--ai", "--depth", "1", path])?;
    assert!(depth.status.success());
    let text = stdout_text(&depth);
    assert!(has_entry(&text, "oneline.txt"), "{text}");
    assert!(!has_entry(&text, "nested.rs"), "{text}");
    assert!(!has_entry(&text, "Cargo.lock"), "{text}");

    let no_git = run(&["--ai", "--no-git", path])?;
    assert!(no_git.status.success());
    let text = stdout_text(&no_git);
    assert!(has_entry(&text, "ignored.txt"), "{text}");
    assert!(!has_entry(&text, "Cargo.lock"), "{text}");

    let hidden = run(&["--ai", "--include-hidden", path])?;
    assert!(hidden.status.success());
    let text = stdout_text(&hidden);
    assert!(has_entry(&text, ".hidden.txt"), "{text}");
    assert!(!has_entry(&text, "Cargo.lock"), "{text}");
    Ok(())
}

#[test]
fn ai_keeps_gitignore_rules() -> io::Result<()> {
    let fixture = fixture(true)?;
    let path = path_str(&fixture.0)?;

    let ai = run(&[path, "--ai"])?;
    assert!(ai.status.success());
    let text = stdout_text(&ai);

    assert!(!has_entry(&text, "ignored.txt"), "{text}");
    assert!(!has_entry(&text, ".gitignore"), "{text}");
    Ok(())
}
