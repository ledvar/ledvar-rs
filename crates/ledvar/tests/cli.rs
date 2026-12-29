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

/// What the YAML tests below share: a snapshot header, and a way to hand a YAML document to the real
/// binary. Gated with them.
#[cfg(feature = "yaml")]
mod yaml_reader {
    use std::process::{Command, Output};
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// The header of a well-formed snapshot; a test appends the `tree` it is about.
    const HEADER: &str = "protocol_version: \"0.1.0\"\n\
                          origin_id: host-1\n\
                          provider_name: files\n\
                          timestamp: 1718800000\n";

    /// A marker no error message may ever contain: it only exists inside the input.
    const SECRET: &str = "SECRET-VALUE-4f1c";

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    /// Runs `ledvar <cmd> --in yaml` (plus `extra` arguments) over `yaml`, written to its own file.
    fn ledvar(cmd: &str, extra: &[&str], yaml: &[u8]) -> Output {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let file = std::env::temp_dir().join(format!("ledvar-yaml-{}-{n}.yaml", std::process::id()));
        std::fs::write(&file, yaml).expect("write temp yaml");
        let out = Command::new(env!("CARGO_BIN_EXE_ledvar"))
            .args([cmd, "--in", "yaml"])
            .args(extra)
            .arg(&file)
            .output()
            .expect("run the ledvar binary");
        let _ = std::fs::remove_file(&file);
        out
    }

    /// A one-node snapshot whose single attribute `v` holds the given YAML sequence items.
    fn one_node(items: &str) -> String {
        format!("{HEADER}tree:\n  - path: [files, /etc/x]\n    content:\n      v:\n{items}")
    }

    fn stdout(out: &Output) -> String {
        String::from_utf8(out.stdout.clone()).expect("utf-8 stdout")
    }

    fn stderr(out: &Output) -> String {
        String::from_utf8(out.stderr.clone()).expect("utf-8 stderr")
    }

    /// Every plain scalar a YAML reader is tempted to interpret reaches the canonical form as the
    /// text that was written. A value that changes on the way in changes its hash.
    #[test]
    fn plain_scalars_of_every_kind_stay_raw_text() {
        let spellings = [
            "0600",
            "off",
            "yes",
            "true",
            "True",
            "null",
            "Null",
            "~",
            "1.50",
            "0x1F",
            "0o17",
            "1e3",
            ".inf",
            ".nan",
            "-0",
            "+1",
            "1_000",
            "2026-01-01",
            "12",
        ];
        for spelling in spellings {
            let out = ledvar(
                "canon",
                &[],
                one_node(&format!("        - {spelling}\n")).as_bytes(),
            );
            assert!(
                out.status.success(),
                "plain `{spelling}` must be accepted: {}",
                stderr(&out)
            );
            let want = format!(r#"{{"v":["{spelling}"]}}"#);
            assert!(
                stdout(&out).contains(&want),
                "plain `{spelling}` must stay raw text, want {want}, got\n{}",
                stdout(&out)
            );
        }
    }

    /// A `!!binary` value keeps its base64 text. Decoding it would hash bytes nobody wrote.
    #[test]
    fn a_binary_tag_does_not_decode_the_value() {
        let out = ledvar("canon", &[], one_node("        - !!binary aGVsbG8=\n").as_bytes());
        assert!(out.status.success(), "{}", stderr(&out));
        assert!(
            stdout(&out).contains(r#"{"v":["aGVsbG8="]}"#),
            "the base64 text must survive as written, got\n{}",
            stdout(&out)
        );
    }

    /// `<<` is an ordinary key, so a merge key cannot copy a mapping into `content` — the node is
    /// refused (its `<<` attribute is not a set of strings) rather than hashed with content the
    /// document never spelled out there.
    #[test]
    fn a_merge_key_is_not_expanded() {
        let yaml =
            format!("{HEADER}base: &b {{v: [a]}}\ntree:\n  - path: [f, x]\n    content:\n      <<: *b\n");
        let out = ledvar("canon", &[], yaml.as_bytes());
        assert!(!out.status.success(), "a merge key must not be expanded");
        assert!(
            !stdout(&out).contains("content#"),
            "nothing may be hashed, got\n{}",
            stdout(&out)
        );
    }

    /// `timestamp` is an integer, and `1_718_800_000` is not a way to write one.
    #[test]
    fn a_timestamp_with_underscores_is_refused() {
        let yaml = one_node("        - a\n").replace("1718800000", "1_718_800_000");
        let out = ledvar("validate", &[], yaml.as_bytes());
        assert!(!out.status.success(), "an underscored timestamp must be refused");
    }

    /// The same key twice is an error, at the top level and inside `content` alike — never a
    /// silent "last one wins".
    #[test]
    fn a_duplicate_key_is_refused() {
        let top = format!("{}origin_id: other\n", one_node("        - a\n"));
        let inner = format!("{HEADER}tree:\n  - path: [f, x]\n    content:\n      v: [a]\n      v: [b]\n");
        for yaml in [top, inner] {
            let out = ledvar("canon", &[], yaml.as_bytes());
            assert!(!out.status.success(), "duplicate key must be refused:\n{yaml}");
        }
    }

    /// An error names where it happened and never echoes the input back: neither a line of the
    /// source, nor the offending value, nor a key. Each document below is refused for a different
    /// reason and carries the marker at the exact spot the error is about.
    #[test]
    fn an_error_never_echoes_the_input() {
        let content = format!("{HEADER}tree:\n  - path: [f, x]\n    content:\n");
        let refused = [
            ("unclosed bracket", format!("{content}      v: [{SECRET}\n")),
            (
                "timestamp of the wrong type",
                one_node("        - a\n").replace("1718800000", SECRET),
            ),
            (
                "duplicate attribute",
                format!("{content}      {SECRET}: [a]\n      {SECRET}: [b]\n"),
            ),
            (
                "duplicate top-level key",
                format!("{content}      v: [a]\n{SECRET}: 1\n{SECRET}: 2\n"),
            ),
            ("unknown anchor", format!("{content}      v: *{SECRET}\n")),
            (
                "scalar where a set is required",
                format!("{content}      v: {SECRET}\n"),
            ),
            (
                "nested sequence as a value",
                format!("{content}      v: [[{SECRET}]]\n"),
            ),
            (
                "mapping as a value",
                format!("{content}      v: [{{{SECRET}: 1}}]\n"),
            ),
            (
                "non-string tag on a value",
                format!("{content}      v: [!!int {SECRET}]\n"),
            ),
            ("invalid escape", format!("{content}      v: [\"\\q{SECRET}\"]\n")),
            ("scalar as the tree", format!("{HEADER}tree: {SECRET}\n")),
            (
                "scalar as a path",
                format!("{HEADER}tree:\n  - path: {SECRET}\n    content: {{}}\n"),
            ),
            (
                "non-string label",
                format!("{content}      v: [a]\nlabels: {{k: [{SECRET}]}}\n"),
            ),
            (
                "sequence as parent",
                format!("{content}      v: [a]\nparent_origin_id: [{SECRET}]\n"),
            ),
        ];
        for (name, yaml) in refused {
            for cmd in ["validate", "canon", "hash"] {
                let out = ledvar(cmd, &[], yaml.as_bytes());
                let err = stderr(&out);
                assert!(!out.status.success(), "{name}: `{cmd}` must refuse it");
                assert!(!err.contains(SECRET), "{name}: `{cmd}` echoed the input: {err}");
                assert!(
                    !stdout(&out).contains(SECRET),
                    "{name}: `{cmd}` echoed it on stdout"
                );
            }
        }
    }

    /// A malformed document is reported as a YAML problem, with the line it is on; and a duplicate
    /// key says so in this tool's words, without the library's advice about its own options.
    #[test]
    fn a_parse_error_says_what_and_where() {
        let unclosed = one_node(&format!("        - [{SECRET}\n"));
        let err = stderr(&ledvar("validate", &[], unclosed.as_bytes()));
        assert!(err.contains("parsing YAML"), "must say what failed: {err}");
        assert!(err.contains("line 9"), "must say where: {err}");

        let duplicate = format!("{}origin_id: other\n", one_node("        - a\n"));
        let err = stderr(&ledvar("validate", &[], duplicate.as_bytes()));
        assert!(
            err.contains("parsing YAML: duplicate mapping key at line 10, column 1"),
            "a duplicate key must be named as one, with its position: {err}"
        );
        assert!(
            !err.contains("Options"),
            "no advice about the library's options: {err}"
        );
    }

    /// Hostile documents are refused, quickly, instead of exhausting memory or the stack: an alias
    /// bomb, absurd nesting, two documents in one file, and bytes that are not UTF-8.
    #[test]
    fn hostile_documents_are_refused() {
        let mut bomb = String::from("a: &a [x, x, x, x, x, x, x, x, x]\n");
        for (prev, this) in ('a'..'j').zip('b'..='j') {
            let refs = vec![format!("*{prev}"); 9].join(", ");
            bomb.push_str(&format!("{this}: &{this} [{refs}]\n"));
        }
        bomb.push_str(&format!("{HEADER}tree: []\nlabels: *j\n"));

        let depth = 20_000;
        let nested = format!("{HEADER}tree: {}{}\n", "[".repeat(depth), "]".repeat(depth));

        let two_documents = format!("{0}---\n{0}", one_node("        - a\n"));

        let mut not_utf8 = one_node("        - a\n").into_bytes();
        not_utf8.extend_from_slice(b"extra: \"\xff\xfe\"\n");

        let cases: [(&str, Vec<u8>); 4] = [
            ("alias bomb", bomb.into_bytes()),
            ("deep nesting", nested.into_bytes()),
            ("two documents", two_documents.into_bytes()),
            ("invalid UTF-8", not_utf8),
        ];
        for (name, yaml) in cases {
            let out = ledvar("canon", &[], &yaml);
            assert!(!out.status.success(), "{name} must be refused");
            assert!(
                stderr(&out).starts_with("error: "),
                "{name} must fail with an error, not a crash: {}",
                stderr(&out)
            );
        }
    }

    /// A large snapshot is not a hostile one. The YAML library's default budget stops at one million
    /// parser events, which is a size, not an attack; the reader lifts it, so YAML accepts what JSON
    /// accepts. One node with more values than that budget proves the cap is gone — while
    /// `hostile_documents_are_refused` proves the caps that matter are not.
    #[test]
    fn a_document_larger_than_the_library_default_is_accepted() {
        /// The library's default `Budget::max_events`, which this document must exceed.
        const LIBRARY_DEFAULT_MAX_EVENTS: usize = 1_000_000;
        let values = LIBRARY_DEFAULT_MAX_EVENTS + 1;

        let mut yaml = format!("{HEADER}tree:\n  - path: [f, x]\n    content:\n      v: [");
        for i in 0..values {
            yaml.push_str(&format!("\"{i}\","));
        }
        yaml.push_str("]\n");

        let out = ledvar("validate", &[], yaml.as_bytes());
        assert!(
            out.status.success(),
            "a document of {values} values must be accepted: {}",
            stderr(&out)
        );
        assert!(stdout(&out).contains("well-formed (1 nodes)"), "{}", stdout(&out));
    }

    /// The input must be UTF-8. A UTF-16 file — with or without its byte-order mark — is refused,
    /// never converted: a conversion would hash text that is not the bytes the caller handed over.
    #[test]
    fn utf16_input_is_refused_not_converted() {
        let text = one_node("        - a\n");
        let little: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let big: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
        let with_mark = |mark: [u8; 2], body: &[u8]| [&mark[..], body].concat();

        let inputs = [
            (
                "UTF-16 LE with a byte-order mark",
                with_mark([0xff, 0xfe], &little),
            ),
            ("UTF-16 BE with a byte-order mark", with_mark([0xfe, 0xff], &big)),
            ("UTF-16 LE without one", little.clone()),
            ("UTF-16 BE without one", big.clone()),
        ];
        for (name, bytes) in inputs {
            for cmd in ["validate", "canon", "hash"] {
                let out = ledvar(cmd, &[], &bytes);
                assert!(!out.status.success(), "{name}: `{cmd}` must refuse it");
                assert!(
                    !stdout(&out).contains("content#"),
                    "{name}: `{cmd}` must hash nothing, got\n{}",
                    stdout(&out)
                );
            }
        }
    }

    /// A UTF-8 byte-order mark at the start of the file — what some editors on Windows write — is
    /// not part of the first key.
    #[test]
    fn a_leading_byte_order_mark_is_ignored() {
        let mut yaml = b"\xef\xbb\xbf".to_vec();
        yaml.extend_from_slice(one_node("        - a\n").as_bytes());
        let out = ledvar("validate", &[], &yaml);
        assert!(out.status.success(), "{}", stderr(&out));
    }

    /// What is written can be read by a reader that *does* resolve types: any string such a reader
    /// would turn into a bool, a number, a null or a date is written quoted, so the YAML this tool
    /// emits never depends on the reader being as literal as this one.
    #[test]
    fn written_strings_a_reader_could_coerce_are_quoted() {
        let ambiguous = [
            "off",
            "yes",
            "true",
            "null",
            "~",
            "0600",
            "1.50",
            "0x1F",
            "1_000",
            "2026-01-01",
            "",
        ];
        let items: String = ambiguous.iter().map(|s| format!("        - \"{s}\"\n")).collect();
        let out = ledvar("diff", &["--baseline", "-o", "yaml"], one_node(&items).as_bytes());
        assert!(out.status.success(), "{}", stderr(&out));
        let text = stdout(&out);
        assert!(
            text.contains("protocol_version: \"0.1.0\"\n"),
            "the version is a string and must be written as one:\n{text}"
        );
        for s in ambiguous {
            assert!(
                text.contains(&format!("      - \"{s}\"\n")),
                "`{s}` must be written quoted:\n{text}"
            );
        }
    }
}
