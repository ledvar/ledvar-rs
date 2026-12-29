# Contributing to ledvar-rs

This is the **reference** implementation of the [Ledvar protocol](https://github.com/ledvar/ledvar).
"Reference" is a constraint, not a title: when this crate and the specification disagree, **the
specification is right and this crate has a bug**. Nothing here is allowed to become the de-facto
truth by accident.

## Before you start

- **A bug, a missing test, a clearer error, a faster path?** Send the PR.
- **A behaviour change that alters a hash?** Then the change belongs in the
  [protocol repository](https://github.com/ledvar/ledvar), not here. Open an issue there first. This
  crate follows; it does not lead.
- **A new dependency in `ledvar-core`?** Open an issue first. See "The core stays small", below.

## Getting set up

Requires a stable Rust toolchain, **1.96+** (the MSRV — CI enforces it). No system dependencies: the
whole workspace is pure Rust, `cargo` fetches everything.

```bash
cargo build
cargo test --workspace --all-features    # 49 tests, including the conformance vectors
cargo fmt --all
cargo clippy --workspace --all-features --all-targets -- -D warnings
```

CI runs exactly those last three, plus `cargo audit`, and gates every release on them. Run them before
you push and there will be no surprises.

## The conformance vectors are not ours

`conformance/` is a **mirror** of the vectors in the protocol repository. Do not edit them here — the
change would be silently reverted the next time they are synced, and worse, this crate would be
proving itself against a contract only it believes in.

```bash
./conformance/sync-check.sh            # verify the mirror is honest (exit 1 on drift)
./conformance/sync-check.sh --write    # re-copy from the protocol repo
```

If a vector is wrong, it is wrong **in the protocol** — fix it there.

## The core stays small

`ledvar-core` depends on `serde` and `sha2`. That is the whole list, and it is deliberate: this crate
hashes untrusted input, and every dependency is something that could be compromised or could disagree
with the spec on an edge case we never see.

- **This project's own code has no `unsafe`** (`#![forbid(unsafe_code)]` in all three crates), and no C
  is compiled into the build — CI checks both. Dependencies are third-party code this project does not
  audit; [`SECURITY.md`](SECURITY.md) says what is and is not claimed about them. The `yaml` feature
  adds more of them, which is why it is opt-in and left out of the release binaries.
- **Canonical hashing is hand-rolled on purpose** — see [`docs/canonical-hashing.md`](docs/canonical-hashing.md).
  A general-purpose JSON serialiser would be one upstream decision away from changing our bytes.

A PR that adds a dependency to the core needs to argue why the risk is worth it. That argument can be
won — but it has to be made.

## Ill-formed input never reaches the hasher

Validation runs first, always ([`SPEC.md` §9](https://github.com/ledvar/ledvar/blob/main/SPEC.md)).
Malformed input produces an `Err`, never a hash. If you find a path where it does not, that is a
security issue — see [`SECURITY.md`](SECURITY.md), and do not open a public issue.

## Tests

Every hash and every `StateStatus` in the conformance vectors is asserted. Every `reject-*` vector is
asserted to be **refused**. When you add behaviour, add both sides: what it accepts *and* what it must
turn away. The second half is the one people forget, and it is the half that keeps hostile input out.

## Pull requests

Work on a branch, open a PR against `main`, keep the diff to one idea. `check` and `audit` must be
green — the branch protection will not let you merge otherwise. No CLA, no sign-off ritual.

## License

By contributing, you agree that your contribution is licensed under **Apache-2.0**
([`LICENSE`](LICENSE)). You keep your copyright; nothing is assigned to anyone.
