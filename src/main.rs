use anyhow::Result;
use clap::Parser;
use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;

mod cli;
mod config;
mod node;
mod render;
mod tree;
mod walker;

use cli::Cli;
use config::Config;

fn main() -> Result<()> {
    let cli = Cli::parse();
    let config = Config::from(&cli);

    let nodes = walker::walk(&config)?;

    let tree = tree::build(&nodes, &config);

    let canonical_root = config
        .root
        .canonicalize()
        .unwrap_or_else(|_| config.root.clone());
    let root_name = canonical_root
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_else(|| {
            config
                .root
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("root")
        });

    let mut modified_tree = tree;
    modified_tree.path = PathBuf::from(format!("{}/", root_name));

    let output = render::ascii(&modified_tree, &config);

    let file_path: Option<PathBuf> = match &cli.output {
        Some(Some(path)) => Some(path.clone()),
        Some(None) => Some("Project Structure.md".into()),
        None => None,
    };

    if let Some(path) = file_path {
        let mut markdown = String::with_capacity(output.len() + 32);
        markdown.push_str("# Project Structure\n\n```\n");
        markdown.push_str(&output);
        markdown.push_str("\n```");
        fs::write(&path, markdown)?;
        println!("Project structure written to {}", path.display());
    } else {
        let stdout = io::stdout();
        let mut out = BufWriter::new(stdout.lock());
        out.write_all(output.as_bytes())?;
        out.write_all(b"\n")?;
        out.flush()?;
    }

    Ok(())
}
