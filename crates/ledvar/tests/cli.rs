//! CLI-level conformance (SPEC §9: an implementation MUST NOT hash ill-formed input). This exercises
//! the real binary — `hash` and `canon` over every `reject-*.json` — which the library-level reject
//! test (`ledvar-core/tests/reject.rs`) does NOT do. That gap is exactly how a *snapshot-level*
//! ill-formed input (bad version, incompatible MAJOR/MINOR, duplicate path) slipped past `hash`.

use std::path::Path;
use std::process::{Command, Output};

fn conformance_dir() -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../conformance")
}

fn run(cmd: &str, file: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ledvar"))
        .arg(cmd)
        .arg(file)
        .output()
        .expect("run the ledvar binary")
}

#[test]
fn hash_and_canon_refuse_every_reject_vector() {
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
        for cmd in ["hash", "canon"] {
            let out = run(cmd, &path);
            assert!(
                !out.status.success(),
                "`ledvar {cmd} {name}` exited 0 — SPEC §9 says ill-formed input MUST NOT be hashed"
            );
        }
        checked += 1;
    }
    assert!(
        checked > 0,
        "no reject-*.json vectors found in the conformance dir"
    );
}

#[test]
fn hash_accepts_a_well_formed_snapshot() {
    // Regression: the ill-formed guard must not reject valid input.
    let good = conformance_dir().join("snapshot-a.json");
    let out = run("hash", &good);
    assert!(
        out.status.success(),
        "hashing a well-formed snapshot must succeed"
    );
}

/// The README promises that this reference reads YAML plain scalars as **raw text** — an unquoted
/// `0600` stays `"0600"`, `off` stays `"off"`, a bare `null` becomes the literal string — so no value
/// is silently coerced (SPEC §4.4: every value is a string) and its hash never shifts. Pin that
/// promise, so a future YAML-crate swap that resolves scalar types instead fails here.
#[cfg(feature = "yaml")]
#[test]
fn yaml_reads_plain_scalars_as_raw_text() {
    let yaml = "protocol_version: 0.1.0\n\
                origin_id: host-1\n\
                provider_name: files\n\
                timestamp: 1718800000\n\
                tree:\n\
                \x20 - path: [files, /etc/x]\n\
                \x20   content:\n\
                \x20     mode: ['0600']\n\
                \x20     raw_mode:\n\
                \x20       - 0600\n\
                \x20     flag:\n\
                \x20       - off\n\
                \x20     nothing:\n\
                \x20       - null\n";
    let file = std::env::temp_dir().join(format!("ledvar-yaml-test-{}.yaml", std::process::id()));
    std::fs::write(&file, yaml).expect("write temp yaml");

    let out = Command::new(env!("CARGO_BIN_EXE_ledvar"))
        .args(["canon", "--in", "yaml"])
        .arg(&file)
        .output()
        .expect("run the ledvar binary");
    let _ = std::fs::remove_file(&file);

    assert!(out.status.success(), "canon over YAML input must succeed");
    let stdout = String::from_utf8(out.stdout).expect("utf-8 output");
    assert!(
        stdout.contains(r#"path      ["files","/etc/x"]"#),
        "flow-sequence path read as strings"
    );
    assert!(
        stdout.contains(r#"{"flag":["off"],"mode":["0600"],"nothing":["null"],"raw_mode":["0600"]}"#),
        "plain scalars must survive as raw text (no bool/int/null coercion): got\n{stdout}"
    );
}

/// YAML in **both** directions (README: read AND write). One flow exercises the decoder and the
/// encoder: (1) the same snapshot authored as JSON and as YAML must `hash` to identical values —
/// format independence, the core promise (SPEC §6); (2) `hash -o yaml` must emit those same hashes,
/// so the write path carries the right bytes. Gated on the `yaml` feature, like the reader test.
#[cfg(feature = "yaml")]
#[test]
fn yaml_round_trips_both_directions() {
    use std::process::Command;

    let json = r#"{"protocol_version":"0.1.0","origin_id":"o","provider_name":"p","timestamp":1,
        "tree":[{"path":["a","b"],"content":{"k":["1","2"],"risk":["Medium"]}},
                {"path":["c"],"content":{"v":["x"]}}]}"#;
    // The SAME snapshot in YAML — every value quoted (SPEC §4.4: values are strings; unquoted YAML
    // would coerce). If the decoder is faithful, this and the JSON above hash identically.
    let yaml = "protocol_version: \"0.1.0\"\n\
                origin_id: \"o\"\n\
                provider_name: \"p\"\n\
                timestamp: 1\n\
                tree:\n\
                \x20 - path: [\"a\", \"b\"]\n\
                \x20   content:\n\
                \x20     k: [\"1\", \"2\"]\n\
                \x20     risk: [\"Medium\"]\n\
                \x20 - path: [\"c\"]\n\
                \x20   content:\n\
                \x20     v: [\"x\"]\n";

    let dir = std::env::temp_dir();
    let pid = std::process::id();
    let jf = dir.join(format!("ledvar-rt-{pid}.json"));
    let yf = dir.join(format!("ledvar-rt-{pid}.yaml"));
    std::fs::write(&jf, json).expect("write json");
    std::fs::write(&yf, yaml).expect("write yaml");

    let bin = env!("CARGO_BIN_EXE_ledvar");
    let hash_json = |file: &std::path::Path, infmt: &str| -> serde_json::Value {
        let out = Command::new(bin)
            .args(["hash", "--in", infmt, "-o", "json"])
            .arg(file)
            .output()
            .expect("run ledvar");
        assert!(
            out.status.success(),
            "hash failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        serde_json::from_slice(&out.stdout).expect("parse hash json output")
    };

    // (1) decoder: JSON input and YAML input give byte-identical hashes.
    let from_json = hash_json(&jf, "json");
    let from_yaml = hash_json(&yf, "yaml");
    assert_eq!(
        from_json, from_yaml,
        "YAML and JSON input must produce identical hashes (format independence)"
    );

    // (2) encoder: `hash -o yaml` carries those same hash values.
    let yaml_out = Command::new(bin)
        .args(["hash", "-o", "yaml"])
        .arg(&jf)
        .output()
        .expect("run ledvar");
    let _ = std::fs::remove_file(&jf);
    let _ = std::fs::remove_file(&yf);
    assert!(yaml_out.status.success(), "hash -o yaml must succeed");
    let yaml_text = String::from_utf8(yaml_out.stdout).expect("utf-8");
    for row in from_json.as_array().expect("array of rows") {
        for key in ["identity_key", "content_hash"] {
            let want = row[key].as_str().unwrap();
            assert!(
                yaml_text.contains(want),
                "YAML output is missing {key} {want}:\n{yaml_text}"
            );
        }
    }
}
