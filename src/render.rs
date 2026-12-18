use crate::{
    cli::{CountMode, Filter, MinimizeMode},
    config::Config,
    tree::TreeNode,
};
use std::borrow::Cow;
use std::fmt::Write as _;

pub fn ascii(root: &TreeNode, config: &Config) -> String {
    let filter = &config.filter;

    let max_width = if config.count.is_some() && config.minimize.is_none() {
        compute_max_width(root, 0, true, filter, config.minimize, true)
    } else {
        0
    };

    let connectors = get_connectors(config.minimize);
    let mut output = String::new();
    let mut prefix = String::new();
    render_node(
        root,
        &mut prefix,
        0,
        true,
        true,
        &mut output,
        config,
        &connectors,
        max_width,
    );
    output
}

#[derive(Clone, Copy)]
struct RenderConnectors {
    branch: &'static str,
    last_branch: &'static str,
    vertical: &'static str,
    indent_space: &'static str,
}

fn get_connectors(mode: Option<MinimizeMode>) -> RenderConnectors {
    match mode {
        Some(MinimizeMode::Ascii) => RenderConnectors {
            branch: "+-- ",
            last_branch: "\\-- ",
            vertical: "|   ",
            indent_space: "    ",
        },
        Some(MinimizeMode::Compact) => RenderConnectors {
            branch: "├ ",
            last_branch: "└ ",
            vertical: "│ ",
            indent_space: "  ",
        },
        None => RenderConnectors {
            branch: "├── ",
            last_branch: "└── ",
            vertical: "│   ",
            indent_space: "    ",
        },
    }
}

fn push_count(out: &mut String, node: &TreeNode, mode: CountMode) {
    match mode {
        CountMode::Lines => {
            if node.is_binary_or_image {
                out.push('(');
                push_bytes(out, node.byte_count);
                out.push(')');
            } else {
                let label = if node.line_count == 1 {
                    "line"
                } else {
                    "lines"
                };
                let _ = write!(out, "({} {})", node.line_count, label);
            }
        }
        CountMode::Bytes => {
            out.push('(');
            push_bytes(out, node.byte_count);
            out.push(')');
        }
    }
}

fn push_bytes(out: &mut String, bytes: u64) {
    if bytes == 1 {
        out.push_str("1 byte");
        return;
    }
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;

    let b = bytes as f64;
    if b < KB {
        let _ = write!(out, "{} bytes", bytes);
    } else if b < MB {
        let _ = write!(out, "{:.3} KB", b / KB);
    } else if b < GB {
        let _ = write!(out, "{:.3} MB", b / MB);
    } else {
        let _ = write!(out, "{:.3} GB", b / GB);
    }
}

fn file_name(path: &std::path::Path) -> Cow<'_, str> {
    path.file_name()
        .map(|s| s.to_string_lossy())
        .unwrap_or_else(|| path.to_string_lossy())
}

fn compute_max_width(
    node: &TreeNode,
    prefix_chars: usize,
    is_last: bool,
    filter: &Filter,
    minimize: Option<MinimizeMode>,
    is_root: bool,
) -> usize {
    match filter {
        Filter::Files if node.is_dir => return 0,
        Filter::Dirs if !node.is_dir => return 0,
        _ => {}
    }

    let connectors = get_connectors(minimize);
    let name_chars = file_name(&node.path).chars().count() + usize::from(node.is_dir);

    let line_len = if is_root {
        name_chars
    } else {
        let connector = if is_last {
            connectors.last_branch
        } else {
            connectors.branch
        };
        prefix_chars + connector.chars().count() + name_chars
    };

    let next_prefix_chars = if is_root {
        0
    } else {
        prefix_chars
            + if is_last {
                connectors.indent_space.chars().count()
            } else {
                connectors.vertical.chars().count()
            }
    };

    let mut max = line_len;
    let count = node.children.len();
    for (i, child) in node.children.iter().enumerate() {
        let child_max = compute_max_width(
            child,
            next_prefix_chars,
            i + 1 == count,
            filter,
            minimize,
            false,
        );
        if child_max > max {
            max = child_max;
        }
    }

    max
}

#[allow(clippy::too_many_arguments)]
fn render_node(
    node: &TreeNode,
    prefix: &mut String,
    prefix_chars: usize,
    is_last: bool,
    is_root: bool,
    output: &mut String,
    config: &Config,
    connectors: &RenderConnectors,
    max_width: usize,
) {
    match config.filter {
        Filter::Files if node.is_dir => return,
        Filter::Dirs if !node.is_dir => return,
        _ => {}
    }

    let name = file_name(&node.path);
    let name_chars = name.chars().count() + usize::from(node.is_dir);

    if !output.is_empty() {
        output.push('\n');
    }

    let node_len = if is_root {
        name_chars
    } else {
        let connector = if is_last {
            connectors.last_branch
        } else {
            connectors.branch
        };
        output.push_str(prefix);
        output.push_str(connector);
        prefix_chars + connector.chars().count() + name_chars
    };
    output.push_str(&name);
    if node.is_dir {
        output.push('/');
    }

    if let Some(count_mode) = config.count {
        if config.minimize.is_some() {
            output.push(' ');
            push_count(output, node, count_mode);
        } else {
            let padding = if max_width >= node_len {
                max_width - node_len + 2
            } else {
                2
            };
            for _ in 0..padding {
                output.push(' ');
            }
            push_count(output, node, count_mode);
        }
    }

    let step = if is_last {
        connectors.indent_space
    } else {
        connectors.vertical
    };
    let next_prefix_chars = if is_root {
        0
    } else {
        prefix_chars + step.chars().count()
    };
    if !is_root {
        prefix.push_str(step);
    }
    let count = node.children.len();
    for (i, child) in node.children.iter().enumerate() {
        render_node(
            child,
            prefix,
            next_prefix_chars,
            i + 1 == count,
            false,
            output,
            config,
            connectors,
            max_width,
        );
    }
    if !is_root {
        let new_len = prefix.len() - step.len();
        prefix.truncate(new_len);
    }
}
