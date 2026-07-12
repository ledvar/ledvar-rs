//! Check C (SPEC §9 protection rules): every `conformance/reject-*.json` is ill-formed and MUST be
//! refused — either at parse time (the wire types and the strict duplicate-key map deserializer) or
//! by `validate` / `validate_node`. Mirrors the protocol repo's `tools/conformance_check.py` Check C:
//! the happy-path golden vectors (see `conformance.rs`) never exercise the "red light".

use ledvar_core::{Node, Snapshot};
use std::path::PathBuf;

fn conformance_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance")
}

/// A document is *refused* iff it fails to deserialize at all, or it deserializes (as a snapshot or a
/// bare node) and then fails validation. SPEC §9 allows either — refusing at parse or at validation.
fn is_refused(raw: &str) -> bool {
    if let Ok(s) = serde_json::from_str::<Snapshot>(raw) {
        return ledvar_core::validate(&s).is_err();
    }
    if let Ok(n) = serde_json::from_str::<Node>(raw) {
        return ledvar_core::validate_node(&n, 0).is_err();
    }
    true // neither shape parsed => refused at parse time
}

#[test]
fn every_reject_vector_is_refused() {
    let dir = conformance_dir();
    let mut checked = 0;
    for entry in std::fs::read_dir(&dir).expect("read conformance dir") {
        let path = entry.expect("dir entry").path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        if !(name.starts_with("reject-") && name.ends_with(".json")) {
            continue;
        }
        let raw = std::fs::read_to_string(&path).expect("read reject vector");
        assert!(
            is_refused(&raw),
            "{name} was NOT refused — SPEC §9 says it is ill-formed and must not be hashed"
        );
        checked += 1;
    }
    // A sanity floor that the glob found vectors at all. Whether the set here is COMPLETE vs the
    // protocol repo is checked by conformance/sync-check.sh — a MANUAL/local check to run before a
    // release; CI does not (and cannot) run it, since CI only checks out this repo, not the protocol
    // repo. So this test does not by itself guarantee no upstream vector is missing.
    assert!(
        checked > 0,
        "no reject-*.json vectors found in the conformance dir"
    );
}
