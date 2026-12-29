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

This section states only what a machine checks on every change. Nothing here depends on someone
having read a dependency's code.

- **This project's own code has no `unsafe`.** All three crates declare `#![forbid(unsafe_code)]`, so
  the compiler refuses it.
- **No C is compiled into the build, and no dependency brings a native library of its own.** CI fails
  if any crate in the tree — default build or any feature, on any platform — uses a C build tool
  (`cc`, `cmake`, `bindgen`, `pkg-config`) or declares a native library to link. That is the whole of
  what is checked. It does not mean the binary touches nothing native: like any Rust program it links
  the operating system's own libraries, and some dependencies call them through binding crates. And
  on Windows this project's own build script runs the system resource compiler to embed the icon.
- **The dependencies are third-party Rust crates, and they do use `unsafe` internally.** This project
  does not audit their code and makes no claim about which parts of it a given run reaches. What it
  does: it keeps the tree small, commits `Cargo.lock`, and runs `cargo audit` on every change. To see
  the tree yourself: `cargo tree -p ledvar`.

### The `yaml` feature

YAML support is **off by default and left out of the release binaries**. It exists only if you build
with `--features yaml`, and then it adds a YAML library and its own dependencies to the tree — list
them with `cargo tree -p ledvar --features yaml`. Everything said above about dependencies applies to
them too: they are not audited here.

**Enabling the feature is therefore your decision to make, with that tree in view.** If your threat
model does not allow dependencies nobody on this project has audited, leave it off: JSON is the
canonical format and needs none of it.

What this project does guarantee about reading YAML is behaviour, and each line below is a test that
fails if it stops being true:

- the input must be UTF-8 — a UTF-16 file is refused, not converted;
- no value is transformed: plain `null`, `0600`, `off` stay text, a `!!binary` value is not decoded,
  a merge key (`<<`) is not expanded;
- a duplicate key is an error;
- documents built to amplify — alias bombs, absurd nesting — are refused;
- an error names the line and the column and never echoes the input.
