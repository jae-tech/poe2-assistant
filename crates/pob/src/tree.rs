//! The passives in Path of Building's copy of the tree, by the game's id.

use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A cluster is smaller than this, so what is farther away is no help.
const NEAR: usize = 6;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct TreePassive {
    /// In English.
    pub name: String,
    /// The id of the closest notable or keystone. `None` for those themselves.
    pub near: Option<String>,
}

#[derive(Default)]
struct Node {
    id: String,
    name: String,
    big: bool,
    links: Vec<u32>,
}

/// Reads `tree.lua`, which Path of Building writes with one field per line and
/// a tab per depth.
pub(crate) fn passives(lua: &str) -> HashMap<String, TreePassive> {
    let nodes = nodes(lua);
    let mut links: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
    for (number, node) in &nodes {
        for other in &node.links {
            links.entry(*number).or_default().insert(*other);
            links.entry(*other).or_default().insert(*number);
        }
    }
    let near = |start: u32| {
        let mut seen = BTreeSet::from([start]);
        let mut edge = vec![start];
        for _ in 0..NEAR {
            let around = edge.iter().filter_map(|n| links.get(n)).flatten();
            edge = around.copied().filter(|n| seen.insert(*n)).collect();
            let mut found = edge.iter().filter_map(|n| nodes.get(n));
            if let Some(big) = found.find(|n| n.big) {
                return Some(big.id.clone());
            }
        }
        None
    };
    nodes
        .iter()
        .filter(|(_, node)| !node.id.is_empty())
        .map(|(number, node)| {
            let passive = TreePassive {
                name: node.name.clone(),
                near: if node.big { None } else { near(*number) },
            };
            (node.id.clone(), passive)
        })
        .collect()
}

fn nodes(lua: &str) -> BTreeMap<u32, Node> {
    let mut out = BTreeMap::new();
    let mut lines = lua.lines().skip_while(|l| *l != "\tnodes={").skip(1);
    let mut open: Option<(u32, Node)> = None;
    let mut in_links = false;
    for line in lines.by_ref().take_while(|l| !l.starts_with("\t}")) {
        let field = line.trim_start_matches('\t');
        let field_end = field.trim_end_matches(',');
        match (line.len() - field.len(), &mut open) {
            (2, _) if field_end == "}" => out.extend(open.take()),
            (2, _) => {
                let number = field.strip_prefix('[').and_then(|f| f.strip_suffix("]={"));
                open = number.and_then(|n| Some((n.parse().ok()?, Node::default())));
                in_links = false;
            }
            (3, Some((_, node))) => {
                in_links = field == "connections={";
                let Some((key, value)) = field_end.split_once('=') else {
                    continue;
                };
                match key {
                    "name" => node.name = quoted(value),
                    "stringId" => node.id = quoted(value),
                    "isNotable" | "isKeystone" => node.big = value == "true",
                    _ => {}
                }
            }
            (5, Some((_, node))) if in_links => {
                let id = field_end.strip_prefix("id=");
                node.links.extend(id.and_then(|n| n.parse::<u32>().ok()));
            }
            _ => {}
        }
    }
    out
}

fn quoted(value: &str) -> String {
    value.trim_matches('"').replace("\\\"", "\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_passives_know_the_closest_notable() {
        let node = |number: u32, name: &str, more: &str| {
            format!(
                "\t\t[{number}]={{\n\t\t\tname=\"{name}\",\n{more}\t\t\tstringId=\"id{number}\"\n\t\t}},\n"
            )
        };
        let to = |n: u32| {
            format!(
                "\t\t\tconnections={{\n\t\t\t\t[1]={{\n\t\t\t\t\tid={n},\n\t\t\t\t\torbit=0\n\t\t\t\t}}\n\t\t\t}},\n"
            )
        };
        let options = "\t\t\toptions={\n\t\t\t\t[1]={\n\t\t\t\t\tid=4,\n\t\t\t\t\tname=\"Other\"\n\t\t\t\t}\n\t\t\t},\n";
        let lua = [
            "\tgroups={\n\t\t[1]={\n\t\t}\n\t},\n\tnodes={\n".to_owned(),
            node(1, "Small", &(to(2) + options)),
            node(2, "Middle", ""),
            node(3, "Big", &(to(2) + "\t\t\tisNotable=true,\n")),
            node(4, "Alone", ""),
            "\t},\n\t\t[9]={\n".to_owned(),
        ]
        .concat();
        let all = passives(&lua);
        assert_eq!(all.len(), 4);
        assert_eq!(all["id1"].name, "Small");
        assert_eq!(all["id1"].near.as_deref(), Some("id3"));
        assert_eq!(all["id3"].near, None);
        assert_eq!(all["id4"].near, None);
    }
}
