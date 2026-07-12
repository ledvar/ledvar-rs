//! Human-readable rendering of a diff, git-style (`+ - ~`), for the terminal.
//!
//! Unchanged nodes are omitted. For a modified node we show *which attribute*
//! changed (and `old → new` for a scalar), computed from the previous and
//! current content. Colour is used only when stdout is a TTY.

use ledvar_core::{Node, Snapshot};
use ledvar_diff::{DiffResult, StateStatus};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::io::IsTerminal;

struct Palette {
    red: &'static str,
    green: &'static str,
    yellow: &'static str,
    dim: &'static str,
    reset: &'static str,
}

fn palette() -> Palette {
    if std::io::stdout().is_terminal() {
        Palette {
            red: "\x1b[31m",
            green: "\x1b[32m",
            yellow: "\x1b[33m",
            dim: "\x1b[2m",
            reset: "\x1b[0m",
        }
    } else {
        Palette {
            red: "",
            green: "",
            yellow: "",
            dim: "",
            reset: "",
        }
    }
}

/// Render the diff of `current` against `previous` as a human-readable summary. `previous` is `None`
/// for a **cold start** (`--baseline`), where every node is `Baseline` and is listed as the initial
/// recorded state.
pub fn render(previous: Option<&Snapshot>, result: &DiffResult) -> String {
    let p = palette();
    // Identity IS the path (SPEC §5), so index the previous tree by path directly —
    // no need to (re)hash here, and rendering stays infallible.
    let prev_by_path: HashMap<&[String], &Node> = previous
        .map(|s| s.tree.iter().map(|n| (n.path.as_slice(), n)).collect())
        .unwrap_or_default();

    let mut out = String::new();
    let (mut added, mut removed, mut modified, mut unchanged, mut baseline) = (0u32, 0u32, 0u32, 0u32, 0u32);

    for dn in &result.nodes {
        let path = dn.node.path.join(" / ");
        match dn.state_status {
            StateStatus::Added => {
                added += 1;
                let _ = writeln!(out, "{}+ {}{}", p.green, path, p.reset);
                for (key, values) in &dn.node.content {
                    let _ = writeln!(out, "{}    + {} = {}{}", p.green, key, join(values), p.reset);
                }
            }
            StateStatus::Removed => {
                removed += 1;
                let _ = writeln!(out, "{}- {}{}", p.red, path, p.reset);
                for (key, values) in &dn.node.content {
                    let _ = writeln!(out, "{}    - {} = {}{}", p.red, key, join(values), p.reset);
                }
            }
            StateStatus::Modified => {
                modified += 1;
                let _ = writeln!(out, "{}~ {}{}", p.yellow, path, p.reset);
                if let Some(prev) = prev_by_path.get(dn.node.path.as_slice()) {
                    attr_changes(&mut out, &p, &prev.content, &dn.node.content);
                }
            }
            StateStatus::Baseline => {
                baseline += 1;
                let _ = writeln!(out, "{}= {}{}", p.dim, path, p.reset);
                for (key, values) in &dn.node.content {
                    let _ = writeln!(out, "{}    = {} = {}{}", p.dim, key, join(values), p.reset);
                }
            }
            StateStatus::Unchanged => unchanged += 1,
        }
    }

    if baseline > 0 {
        let _ = writeln!(
            out,
            "\n{}baseline: {} nodes recorded (cold start){}",
            p.dim, baseline, p.reset
        );
    } else if added + removed + modified == 0 {
        let _ = writeln!(out, "{}no changes ({} nodes){}", p.dim, unchanged, p.reset);
    } else {
        let _ = writeln!(
            out,
            "\n{}{} added, {} removed, {} modified, {} unchanged{}",
            p.dim, added, removed, modified, unchanged, p.reset
        );
    }
    out
}

fn attr_changes(
    out: &mut String,
    p: &Palette,
    prev: &BTreeMap<String, BTreeSet<String>>,
    curr: &BTreeMap<String, BTreeSet<String>>,
) {
    let empty = BTreeSet::new();
    let mut keys: BTreeSet<&String> = BTreeSet::new();
    keys.extend(prev.keys());
    keys.extend(curr.keys());

    for key in keys {
        let pv = prev.get(key).unwrap_or(&empty);
        let cv = curr.get(key).unwrap_or(&empty);
        if pv == cv {
            continue;
        }
        if pv.len() == 1 && cv.len() == 1 {
            let (old, new) = (pv.iter().next().unwrap(), cv.iter().next().unwrap());
            let _ = writeln!(out, "{}    ~ {} : {} → {}{}", p.yellow, key, old, new, p.reset);
        } else {
            for v in pv.difference(cv) {
                let _ = writeln!(out, "{}    - {} {}{}", p.red, key, v, p.reset);
            }
            for v in cv.difference(pv) {
                let _ = writeln!(out, "{}    + {} {}{}", p.green, key, v, p.reset);
            }
        }
    }
}

fn join(values: &BTreeSet<String>) -> String {
    values.iter().cloned().collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ledvar_diff::diff;

    fn node(path: &[&str], content: &[(&str, &[&str])]) -> Node {
        Node {
            path: path.iter().map(|s| s.to_string()).collect(),
            content: content
                .iter()
                .map(|(k, vs)| (k.to_string(), vs.iter().map(|s| s.to_string()).collect()))
                .collect(),
            labels: BTreeMap::new(),
            refs: Vec::new(),
        }
    }

    fn snap(nodes: Vec<Node>) -> Snapshot {
        Snapshot {
            protocol_version: "0.1.0".into(),
            origin_id: "o".into(),
            provider_name: "p".into(),
            timestamp: 0,
            fingerprint: None,
            parent_origin_id: None,
            labels: BTreeMap::new(),
            tree: nodes,
        }
    }

    #[test]
    fn renders_markers_and_attribute_changes() {
        // Domain-neutral data (the implementation treats content as opaque strings,
        // so the choice is arbitrary). Tests run without a TTY, so output is colour-free.
        let prev = snap(vec![
            node(&["vm-1"], &[("cpu", &["4"]), ("tags", &["web"])]),
            node(&["vm-old"], &[]),
        ]);
        let curr = snap(vec![
            node(&["vm-1"], &[("cpu", &["8"]), ("tags", &["web", "prod"])]),
            node(&["vm-new"], &[]),
        ]);
        let out = render(Some(&prev), &diff(Some(&prev), &curr).unwrap());

        assert!(out.contains("~ vm-1"), "modified marker");
        assert!(out.contains("cpu : 4 → 8"), "scalar change");
        assert!(out.contains("+ tags prod"), "added value");
        assert!(out.contains("+ vm-new"), "added node");
        assert!(out.contains("- vm-old"), "removed node");
        assert!(out.contains("1 added, 1 removed, 1 modified, 0 unchanged"));
    }

    #[test]
    fn renders_no_changes() {
        let s = snap(vec![node(&["a"], &[("k", &["v"])])]);
        let out = render(Some(&s), &diff(Some(&s), &s).unwrap());
        assert!(out.contains("no changes"));
    }

    #[test]
    fn renders_cold_start_baseline() {
        // No previous (cold start): every node is Baseline and listed as the initial state.
        let s = snap(vec![node(&["a"], &[("k", &["v"])]), node(&["b"], &[])]);
        let out = render(None, &diff(None, &s).unwrap());
        assert!(out.contains("= a"), "baseline node listed");
        assert!(out.contains("= k = v"), "baseline attribute listed");
        assert!(out.contains("baseline: 2 nodes recorded (cold start)"));
    }
}
