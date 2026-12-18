use crate::{cli::CountMode, config::Config, node::Node};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct TreeNode {
    pub path: PathBuf,
    pub is_dir: bool,
    pub is_binary_or_image: bool,
    pub line_count: usize,
    pub byte_count: u64,
    pub children: Vec<TreeNode>,
}

pub fn build(nodes: &[Node], config: &Config) -> TreeNode {
    let node_map: HashMap<&Path, &Node> = nodes
        .iter()
        .map(|n| (n.path.as_path(), n))
        .collect();
    let mut children_map: HashMap<&Path, Vec<&Node>> = HashMap::with_capacity(nodes.len());

    for node in nodes {
        if let Some(parent) = node.path.parent() {
            children_map.entry(parent).or_default().push(node);
        }
    }

    fn build_node(
        path: &Path,
        node_map: &HashMap<&Path, &Node>,
        children_map: &HashMap<&Path, Vec<&Node>>,
        config: &Config,
    ) -> TreeNode {
        let node_data = node_map.get(path).copied();

        let is_dir = node_data.map(|n| n.is_dir).unwrap_or(true);
        let mut children = Vec::new();

        if is_dir
            && let Some(child_nodes) = children_map.get(path)
        {
            children.reserve(child_nodes.len());
            for child in child_nodes {
                children.push(build_node(
                    child.path.as_path(),
                    node_map,
                    children_map,
                    config,
                ));
            }
        }

        children.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.path.cmp(&b.path)));

        let mut line_count = node_data.map(|n| n.line_count).unwrap_or(0);
        let mut byte_count = node_data.map(|n| n.byte_count).unwrap_or(0);
        let is_binary_or_image = node_data.map(|n| n.is_binary_or_image).unwrap_or(false);

        if is_dir {
            line_count = 0;
            byte_count = 0;
            for child in &children {
                if config.count == Some(CountMode::Lines) {
                    if !child.is_binary_or_image {
                        line_count += child.line_count;
                    }
                } else {
                    byte_count += child.byte_count;
                }
            }
        }

        TreeNode {
            path: path.to_path_buf(),
            is_dir,
            is_binary_or_image,
            line_count,
            byte_count,
            children,
        }
    }

    build_node(config.root.as_path(), &node_map, &children_map, config)
}
