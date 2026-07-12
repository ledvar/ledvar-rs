//! Conformance: diffing the golden snapshot pair must reproduce the protocol's
//! StateStatus classification (DIFF.md §5).

use ledvar_core::Snapshot;
use ledvar_diff::diff;
use std::path::{Path, PathBuf};

fn conformance_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance")
}

#[derive(serde::Deserialize)]
struct Vectors {
    diff: DiffVector,
}

#[derive(serde::Deserialize)]
struct DiffVector {
    previous: String,
    current: String,
    statuses: Vec<ExpectedStatus>,
}

#[derive(serde::Deserialize)]
struct ExpectedStatus {
    path: Vec<String>,
    status: String,
}

fn load(dir: &Path, file: &str) -> Snapshot {
    let raw = std::fs::read_to_string(dir.join(file)).expect("read snapshot");
    serde_json::from_str(&raw).expect("parse snapshot")
}

#[test]
fn diff_matches_golden_statuses() {
    let dir = conformance_dir();
    let raw = std::fs::read_to_string(dir.join("vectors.json")).expect("read vectors.json");
    let vectors: Vectors = serde_json::from_str(&raw).expect("parse vectors.json");

    let previous = load(&dir, &vectors.diff.previous);
    let current = load(&dir, &vectors.diff.current);
    let result = diff(Some(&previous), &current).expect("well-formed golden snapshots");

    for expected in &vectors.diff.statuses {
        let got = result
            .nodes
            .iter()
            .find(|n| n.node.path == expected.path)
            .unwrap_or_else(|| panic!("node {:?} missing from diff", expected.path));
        assert_eq!(
            format!("{:?}", got.state_status),
            expected.status,
            "status mismatch for {:?}",
            expected.path
        );
    }
    assert_eq!(
        result.nodes.len(),
        vectors.diff.statuses.len(),
        "unexpected node count"
    );
}
