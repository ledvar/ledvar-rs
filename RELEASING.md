# Releasing `ledvar-rs`

The steps for cutting a version, in order. They are written down so that no release depends on
anyone's memory — and the workflows refuse a release that was not done in this order wherever they can.

The workspace publishes three crates in lock-step (`ledvar-core`, `ledvar-diff`, `ledvar`) on
crates.io, and the `ledvar` CLI as signed binaries on GitHub.

## Before the pull request

1. Work on a topic branch cut from `main`. Nothing lands on `main` directly.
2. `CHANGELOG.md` has a section for the version, the section carries the **release date**, and every
   entry in it sits under a heading (`### Added`, `### Changed`, `### Fixed`...). Within a heading,
   what matters most to a user comes first; housekeeping (CI, lockfile, this file) comes last.
3. `version` in the workspace `Cargo.toml` is that version, and so are the two internal dependency
   versions next to it. Before 1.0, a breaking change or a new feature bumps the **minor**; a fix
   bumps the **patch**.
4. No dependency comes from a sibling directory, a git URL or a `[patch]`.

## The pull request

5. Open the pull request against `main`. Every job of the gate must be green: `check`, `package`,
   `msrv`, `registry-only`, `audit`.
6. Merge.

## Rehearsing the release

The release workflow only runs on a tag, so it is rehearsed before anything irreversible happens.

7. From an up-to-date `main`, push a pre-release tag — one with a hyphen:
   ```bash
   git switch main && git pull --ff-only
   git tag -s vX.Y.Z-test1 -m "release pipeline rehearsal"
   git push origin vX.Y.Z-test1
   ```
8. Wait for the `release` workflow. The draft under **Releases** must hold, for each of the four
   platforms, the archive, its SBOM (`.cdx.json`) and a `.sha256` for each: **16 files**.
9. Delete the draft, then the tag:
   ```bash
   git push origin --delete vX.Y.Z-test1 && git tag -d vX.Y.Z-test1
   ```

## Publishing the crates

10. From the same `main`, in dependency order — each one waits for the previous to be indexed:
    ```bash
    cargo publish -p ledvar-core --locked
    cargo publish -p ledvar-diff --locked
    cargo publish -p ledvar --locked
    ```
    A published version cannot be replaced, only yanked. That is why the rehearsal comes first. If a
    command ends in a network error after `Uploading`, do not run it again: check crates.io first —
    the upload may have arrived and only the answer been lost.

## Publishing the binaries

11. Tag **the commit that was published**, signed, and push the tag:
    ```bash
    git tag -s vX.Y.Z -m "ledvar-rs X.Y.Z"
    git push origin vX.Y.Z
    ```
    The workflow stops before building anything if the tag is not on `main`.
12. Download the eight files that are not checksums — four archives, four SBOMs — and sign each one
    locally. The private key never reaches CI.
    ```bash
    for f in ledvar-vX.Y.Z-*.tar.gz ledvar-vX.Y.Z-*.zip ledvar-vX.Y.Z-*.cdx.json; do
      gpg --armor --detach-sign "$f"
    done
    ```
13. Upload the eight `.asc` files to the draft.
14. Replace the placeholder notes: what changed, the downloads table, and how to verify the
    signatures and the SBOM. The previous release is the template.
15. Publish the release. It becomes immutable: its files can never be replaced.

## After

16. Check the three crates on crates.io and on docs.rs.
17. Delete the merged branch.
18. Update the website if the version, the files or the verification steps changed.

## Platforms

Prebuilt binaries: Linux x86_64 and aarch64 (static musl), Windows x86_64, macOS Apple Silicon.
There is no macOS Intel build, and none is to be added: the platform is discontinued.

## Repository settings this relies on

- `main` is protected: changes arrive by pull request, and the required checks are named exactly as
  the jobs are (`check`, `package`, `msrv`, `registry-only`, `audit`) — not `ci / check`, which is
  the name the same jobs take inside the release workflow.
- Tags matching `v*` are protected: only an administrator creates, moves or deletes one.
- Release immutability is on.
