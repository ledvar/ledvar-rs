//! Conformance: every example node must reproduce the protocol's golden hashes.
//! Vectors live in the workspace-level `conformance/` directory.

use ledvar_core::{Node, Snapshot};
use std::path::{Path, PathBuf};

fn conformance_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance")
}

#[derive(serde::Deserialize)]
struct Vectors {
    nodes: Vec<NodeVector>,
    empty_content_hash: String,
    snapshots: Vec<SnapshotVector>,
}

#[derive(serde::Deserialize)]
struct NodeVector {
    file: String,
    identity_key: String,
    content_hash: String,
}

#[derive(serde::Deserialize)]
struct SnapshotVector {
    file: String,
    nodes: Vec<SnapshotNodeVector>,
}

#[derive(serde::Deserialize)]
struct SnapshotNodeVector {
    path: Vec<String>,
    identity_key: String,
    content_hash: String,
}

fn load_vectors(dir: &Path) -> Vectors {
    let raw = std::fs::read_to_string(dir.join("vectors.json")).expect("read vectors.json");
    serde_json::from_str(&raw).expect("parse vectors.json")
}

#[test]
fn example_nodes_match_golden_hashes() {
    let dir = conformance_dir();
    let vectors = load_vectors(&dir);

    for v in &vectors.nodes {
        let node_raw = std::fs::read_to_string(dir.join(&v.file)).expect("read node file");
        let node: Node = serde_json::from_str(&node_raw).expect("parse node");
        assert_eq!(
            node.identity_key().expect("well-formed vector node"),
            v.identity_key,
            "identity_key mismatch for {}",
            v.file
        );
        assert_eq!(
            node.content_hash().expect("well-formed vector node"),
            v.content_hash,
            "content_hash mismatch for {}",
            v.file
        );
    }
    assert!(!vectors.nodes.is_empty(), "no vectors loaded");
}

#[test]
fn snapshot_nodes_match_golden_hashes() {
    // CONFORMANCE.md lists hashes for the snapshot-a/b nodes too (three identities and four
    // contents appear ONLY there, e.g. the modified `user:app`). The diff conformance test checks
    // the StateStatus classification, not these exact values — SPEC §11 requires reproducing
    // every listed hash, so they are asserted here.
    let dir = conformance_dir();
    let vectors = load_vectors(&dir);
    assert!(!vectors.snapshots.is_empty(), "no snapshot vectors loaded");

    for sv in &vectors.snapshots {
        let raw = std::fs::read_to_string(dir.join(&sv.file)).expect("read snapshot file");
        let snapshot: Snapshot = serde_json::from_str(&raw).expect("parse snapshot");
        ledvar_core::validate(&snapshot).expect("well-formed golden snapshot");
        assert_eq!(
            snapshot.tree.len(),
            sv.nodes.len(),
            "{}: vector covers every node of the snapshot",
            sv.file
        );
        for expected in &sv.nodes {
            let node = snapshot
                .tree
                .iter()
                .find(|n| n.path == expected.path)
                .unwrap_or_else(|| panic!("{}: node {:?} missing", sv.file, expected.path));
            assert_eq!(
                node.identity_key().expect("well-formed vector node"),
                expected.identity_key,
                "identity_key mismatch for {:?} in {}",
                expected.path,
                sv.file
            );
            assert_eq!(
                node.content_hash().expect("well-formed vector node"),
                expected.content_hash,
                "content_hash mismatch for {:?} in {}",
                expected.path,
                sv.file
            );
        }
    }
}

#[test]
fn empty_content_matches_golden_hash() {
    // The boundary vector from CONFORMANCE.md §2b: a node with no attributes canonicalizes to `{}`
    // and has a fixed content_hash. No example file carries it, so it is pinned here.
    let vectors = load_vectors(&conformance_dir());
    let node = Node {
        path: vec!["boundary".to_string()],
        content: Default::default(),
        labels: Default::default(),
        refs: Vec::new(),
    };
    assert_eq!(node.canonical_content(), "{}");
    assert_eq!(
        node.content_hash().expect("well-formed node"),
        vectors.empty_content_hash
    );
}
