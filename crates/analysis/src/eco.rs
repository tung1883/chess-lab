//! Opening names, from a trie of SAN moves.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Deserialize, Default)]
struct Node {
    eco: Option<String>,
    name: Option<String>,
    #[serde(default)]
    children: HashMap<String, Node>,
}

fn trie() -> &'static Node {
    static TRIE: OnceLock<Node> = OnceLock::new();
    TRIE.get_or_init(|| serde_json::from_str(include_str!("../assets/eco.json")).unwrap_or_default())
}

/// The deepest named line along `sans`, as "B90 Sicilian Defense: Najdorf Variation".
pub fn name<S: AsRef<str>>(sans: &[S]) -> Option<String> {
    let mut node = trie();
    let mut best = None;
    for san in sans {
        let Some(next) = node.children.get(san.as_ref()) else { break };
        node = next;
        if let (Some(e), Some(n)) = (&node.eco, &node.name) {
            best = Some(format!("{e} {n}"));
        }
    }
    best
}
