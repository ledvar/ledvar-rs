# Changelog

All notable changes to `ledvar-rs` (the `ledvar-core`, `ledvar-diff`, and `ledvar` crates, versioned
in lock-step) are documented here. The format follows [Keep a Changelog](https://keepachangelog.com/).
This project uses pre-1.0 SemVer (`0.y.z`): the **minor** bumps for features or breaking changes,
the **patch** for fixes.

## [Unreleased]

### Changed
- **The optional `yaml` feature reads and writes YAML with `serde-saphyr` instead of `serde_yaml_ng`.**
  `serde_yaml_ng` parses through `unsafe-libyaml`, a machine translation of C that is no longer
  maintained (RUSTSEC-2024-0449). `serde-saphyr` is written in Rust, and at the version adopted here (3.2.0) it and its parser forbid
  `unsafe` in their own code. The default
  build and the release binaries never contained either: this only concerns builds made with
  `--features yaml`. Hashes do not change — the same accepted input gives the same `identity_key` and
  `content_hash` as before. What does change, with `--features yaml`:
  - **Output quoting.** Strings are written with double quotes instead of single ones, and every
    string a type-resolving reader could coerce is now quoted: `off`, `yes`, `1_000` and `2026-01-01`
    used to be written bare. `protocol_version` is written as `"0.1.0"`.
  - **Error messages** for malformed YAML are worded differently, and no longer quote anything from
    the input: not the offending value, and not the key when a key is duplicated.
  - **A value explicitly tagged as a non-string** (`!!int 12`) where a string is required is now
    refused instead of being read as `"12"`.
  - **A file that starts with a UTF-8 byte-order mark** is now accepted.
  - **Documents built to amplify are refused**, where they used to be read at any cost: nesting
    deeper than 64 levels, more than 50,000 anchors or 50,000 aliases, or aliases that expand to more
    than 1,000,000 events. A 200 kB document of that last kind used to take 39 seconds;
    it is now refused in a fraction of a second. A document that is merely large is not
    limited: size is bounded by memory, as with JSON.

### Fixed
- **`SECURITY.md` no longer says the default build has no `unsafe`.** That was true of this project's
  own code — all three crates forbid it — and not of its dependencies, which use `unsafe` internally.
  The section now states only what is checked on every change: the compiler forbids `unsafe` in this
  project's code, CI fails if any dependency compiles C or brings a native library of its own, and the behaviour
  promised for YAML input is pinned by tests. It says plainly that the dependencies are not audited
  here, and that enabling the `yaml` feature is a choice made with its dependency tree in view.
  Nothing in the build changed; the statement did.
- **The Windows release archive now ships its text files with the same line endings as every other
  archive.** The `.zip` is built on a Windows runner, where git converted `LICENSE`, `NOTICE`,
  `README.md` and `CHANGELOG.md` to Windows line endings (CRLF) on checkout. The text read the same,
  but the files were not byte-identical to the ones in the repository and in the other archives, so
  their checksums differed — `LICENSE` did not match the official Apache License 2.0 file. A
  `.gitattributes` now keeps text files in LF on every platform. The binary was never affected.

## [0.1.2] — 2026-12-29

### Fixed
- **The `LICENSE` file is now the verbatim text of the Apache License 2.0. This is not a change of
  licence.** The three crates and the `ledvar` binary have been under the Apache License 2.0 since
  the first release, and `Cargo.toml`, the README and `NOTICE` have said so all along. The `LICENSE`
  file, though, was not a faithful copy of that licence: several clauses were worded differently
  from the official text. It is now the official text, byte for byte, as published at
  <https://www.apache.org/licenses/LICENSE-2.0.txt> (SHA-256
  `cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30`). The copyright notice is where
  it has always been, in `NOTICE`. Versions published before this one carry the earlier file; they
  are offered under the Apache License 2.0 all the same.

## [0.1.1] — 2026-12-28

### Fixed
- The three published crates now ship `LICENSE` and `NOTICE`. `cargo publish` packages only a
  crate's own directory, so the workspace-root files never reached crates.io: `0.1.0` of `ledvar`,
  `ledvar-core` and `ledvar-diff` carries the `license = "Apache-2.0"` identifier but not the
  licence text. Each crate now holds a committed copy of both files; the root stays the single
  source of truth, and a CI job (`package`) fails when a copy drifts from it or when a crate's
  package would ship without either file.

### Added
- **A signed SBOM with every release binary.** Each archive now comes with
  `ledvar-<version>-<target>.cdx.json` — CycloneDX JSON listing every crate linked into that binary,
  with version, source SHA-256 and licence — plus its own `.sha256`, and it is signed locally like
  the binary. One per platform, because the dependency set differs per platform. The release fails
  unless each file lists exactly what `cargo tree` links for its target. It states what is in the
  binary; it is not build provenance, and the README says so. Releases before this one have none.
- **A release can only be cut from `main`.** The release workflow is triggered by a tag, and a tag
  trigger does not look at branches: a `v*` tag on a work branch would have built and drafted a
  release from code that never went through a pull request. The workflow now stops, before anything
  is compiled, unless the tagged commit is on the default branch.
- CI — a `msrv` job compiles the workspace, test targets included, with the `rust-version` it
  declares (read from `Cargo.toml`, not repeated in the workflow). The declared minimum was a promise
  nothing verified: the gate ran on `stable` only. Checked with Rust 1.96 before adding the job: it
  already held.
- CI — a `registry-only` job refuses a change in which any dependency comes from somewhere other
  than crates.io: a sibling directory, a git URL or a `[patch]`. It asks Cargo where each dependency
  is actually resolved from, so `Cargo.toml` and `Cargo.lock` are both covered. `main` is reached only
  through a pull request, so nothing that builds only on one machine can land there.
- **`RELEASING.md`** — the release steps, in order: the pull request, the rehearsal with a pre-release
  tag, publishing the crates, tagging, signing the binaries and the SBOMs locally, publishing the
  release. Written down so that no release depends on anyone's memory.

### Removed
- **The prebuilt macOS Intel binary (`x86_64-apple-darwin`).** The platform is discontinued:
  Apple sold its last Intel Mac in June 2023, and macOS Tahoe (2025) is the last macOS that runs on
  one. `cargo install ledvar` builds it from source on an Intel Mac. The crates themselves are unaffected: this is about which binaries a release carries.

### Security
- `Cargo.lock` refreshed: `serde_json` 1.0.150 → 1.0.157, clearing RUSTSEC-2026-0649,
  RUSTSEC-2026-0650 and RUSTSEC-2026-0659. The golden hash vectors are unchanged.

## [0.1.0] — 2026-07-12

First public release: the reference implementation of the Ledvar protocol (protocol version
`0.1.x`, MAJOR 0).

### Added
- `ledvar-core` — the wire data model (`Snapshot`/`Node`/`Ref`), canonical content-addressed
  hashing (hand-rolled, streaming — see `docs/canonical-hashing.md`), and well-formedness
  (`validate`/`validate_node`). Dependencies: `serde` + `sha2` only. Also exposes
  `canonical_json_string` — the SPEC §6.1 string encoding as a public helper, so higher layers
  (e.g. an ecosystem canonicalising the non-hashed `labels`/`refs`) stay byte-identical without
  re-implementing the escaping rules.
- `ledvar-diff` — the optional companion standard (DIFF.md): `diff()`, the five exhaustive
  `StateStatus` values, and the `DiffNode`/`DiffResult` representation types.
- `ledvar` CLI — `validate`, `hash`, `diff`, `canon`, `schema`; input and output formats are
  independent axes (`--in`/`--out`).
- `conformance/` — golden vectors mirrored from the protocol repo (including the astral vectors
  that pin code-point vs UTF-16 ordering, and every `reject-*` ill-formed case), with tests
  reproducing every hash and `StateStatus`, plus `sync-check.sh` to keep them in sync.
- CI — only the official `actions/checkout` runs with repo credentials; toolchain via `rustup` and
  `cargo-audit` via `cargo install`. The check job covers the default build and `--all-features`;
  a separate job runs `cargo audit`.

### Design decisions
- **Hashing never sees ill-formed input** (SPEC §9). `Node::identity_key`/`Node::content_hash`
  validate the node and return `Result`; `ledvar_diff::diff` validates both snapshots and returns
  `Result`. The guarantee lives in the library, not in caller discipline.
- **YAML is opt-in** behind the `yaml` feature; the default build is JSON-only. Two reasons: the
  maintained `serde_yaml_ng` pulls `unsafe-libyaml` (no unsafe/C in the default build), and YAML
  1.1 coerces bare `no`/`yes`/`on`/`off` into booleans while every Ledvar value is a string
  (SPEC §4.4) — quote bool-ish values. XML and Protocol Buffers are format-dispatch stubs until a
  real consumer needs them.
- **Strict parsing at the boundary**: duplicate object keys are rejected (not silently collapsed),
  unknown fields are ignored as SPEC §9 requires, and `hash`/`canon` surface the real parse error
  for malformed input.
- **MSRV: Rust 1.96**, edition 2024.

