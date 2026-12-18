use crate::cli::{Cli, CountMode, Filter, MinimizeMode};
use std::path::PathBuf;

pub struct Config {
    pub root: PathBuf,
    pub include_hidden: bool,
    pub use_gitignore: bool,
    pub exclude_patterns: Vec<String>,
    pub depth: Option<usize>,
    pub filter: Filter,
    pub count: Option<CountMode>,
    pub minimize: Option<MinimizeMode>,
    /// Drop generated lockfiles by exact file name; enabled by --ai only.
    pub exclude_generated: bool,
}

impl From<&Cli> for Config {
    fn from(cli: &Cli) -> Self {
        let patterns: Vec<String> = cli
            .exclude
            .as_deref()
            .unwrap_or_default()
            .split_whitespace()
            .map(String::from)
            .collect();

        Self {
            root: cli.root(),
            include_hidden: cli.include_hidden,
            use_gitignore: !cli.no_git,
            exclude_patterns: patterns,
            depth: cli.depth,
            filter: cli.filter.clone().unwrap_or(Filter::All),
            count: cli
                .count
                .or(if cli.ai { Some(CountMode::Lines) } else { None }),
            minimize: cli.minimize.or(if cli.ai {
                Some(MinimizeMode::Compact)
            } else {
                None
            }),
            exclude_generated: cli.ai,
        }
    }
}
