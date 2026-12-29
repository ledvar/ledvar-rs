# Security policy

## Reporting a vulnerability

**Do not open a public issue.**

Report privately through GitHub: **[Security → Report a vulnerability](https://github.com/ledvar/ledvar-rs/security/advisories/new)**.
If that is unavailable to you, email **maykon.lma@gmail.com** — encrypted with the
[project signing key](https://ledvar.org/ledvar-public-key.asc) if you prefer
(fingerprint `750F 73CA 0EC5 9FB3 D945  CA12 911C CB7A 80D3 49FB`).

Please include the crate and version, the input that triggers it, and what you expected instead. A
failing test is the most useful thing you can send.

You will get an acknowledgement within **7 days**. There is no bounty; there is credit, if you want it.

## What counts as a vulnerability

This crate hashes and compares state that often comes from **untrusted input** — a snapshot collected
from a machine you do not control, a file someone sent you. Treat as security issues:

- **A wrong hash.** Any input that hashes differently here than the protocol's canonical form
  requires. This is the worst kind of bug in this codebase: the hash *is* the product. A silent
  divergence means two systems disagree about reality while both report success.
- **Malformed input that gets hashed instead of refused.** Validation runs before hashing, by design
  ([`SPEC.md` §9](https://github.com/ledvar/ledvar/blob/main/SPEC.md)). Anything that slips past it is
  a hole.
- **A panic, hang, or unbounded allocation on untrusted input.** The CLI is meant to be safe to point
  at a hostile file. It must fail with an error, not die.
- **A dependency with a known advisory.** CI runs `cargo audit` on every change and gates releases on
  it, but tell us if you spot one it misses.

Ordinary bugs — a confusing message, a missing flag, a slow path — are not security issues. Open them
publicly; they are welcome.

## Supported versions

Only the **latest** published version of each crate. The three crates
(`ledvar-core`, `ledvar-diff`, `ledvar`) are versioned in lock-step.

Pre-1.0, a fix ships as a new MINOR or PATCH — there are no backports to older lines.

## Verifying what you downloaded

Every release artifact is signed with a GPG key that never touches CI, and a published release is
immutable. See **[Verifying a release](README.md#verifying-a-release)**.

## The unsafe surface

**The project's own code has no `unsafe`.** All three crates declare `#![forbid(unsafe_code)]`, so the
compiler refuses it. There is **no C** anywhere in the build, and no code translated from C.

**The dependencies are a different matter, and some of them do use `unsafe` internally.** In the
default build — the one the release binaries are made from — those are:

- under `ledvar-core`: `sha2` and the crates it is built on (`block-buffer`, `hybrid-array`,
  `cpufeatures`, `const-oid`), and `serde`;
- added by the CLI: `serde_json` (with `memchr`, `itoa`, `zmij`), `anyhow`, and `clap` with its
  terminal-handling crates.

All of it is hand-written Rust in widely used, maintained crates, and all of it is on the path this
tool runs: hashing, reading JSON, parsing arguments.

The **`yaml`** feature is opt-in and pulls `serde-saphyr`. That library and its parser forbid `unsafe`
in their own code, like this project does. The crates it brings in do not all do the same:

| Crate | Uses `unsafe` | Does this tool reach it? |
|---|---|---|
| `smallvec` | yes | **Yes** — the YAML parser stores its events in it. |
| `num-traits` | yes (one block) | **Yes** — used when a number is parsed (`timestamp`). |
| `encoding_rs`, with `simdutf8`, `scopeguard`, `core_detect` | yes | **No** — it decodes UTF-16 and other encodings for *stream* input. This tool hands the library bytes already in memory, which are checked as UTF-8 by the standard library; a UTF-16 file is refused, not transcoded. The crates are compiled in, not called. |
| `base64` | yes | **No** — it decodes `!!binary` values and encodes byte strings. This tool turns the first off and never writes the second. Compiled in, not called. |

"Not called" is read from how the library is invoked, not proved by a tool: treat those crates as
present in the binary. If your threat model does not allow the extra dependencies, do not enable the
feature — the release binaries are built without it.
