#!/usr/bin/env bash
# Keep this crate's conformance vectors in sync with the PROTOCOL repo's examples/.
#
# The vector node/snapshot files here are copies of `ledvar/examples/*.json`. Manual copies rot — the
# astral vectors once existed in the protocol repo but not here, leaving the reference impl untested on
# the one rule (code-point vs UTF-16) they exist to pin. This turns that drift into a hard error.
#
# INTERIM: this copy + script are temporary. After launch, once the protocol's conformance vectors are
# published on crates.io, this copied directory is removed and the vectors are consumed from that crate
# (single source of truth) — this script goes away with it.
#
#   ./sync-check.sh            # CHECK: exit 1 if any vector here differs from the protocol repo
#   ./sync-check.sh --write    # COPY the protocol's vectors into here (then update vectors.json hashes)
#
# Protocol examples dir: $LEDVAR_PROTOCOL_DIR, else ../../ledvar/examples (the dev checkout layout).
# In isolated CI (no protocol checkout beside it) set LEDVAR_PROTOCOL_DIR or skip this step.
set -euo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SRC="${LEDVAR_PROTOCOL_DIR:-$HERE/../../ledvar/examples}"
WRITE=0; [ "${1:-}" = "--write" ] && WRITE=1

if [ ! -d "$SRC" ]; then
  echo "protocol examples dir not found: $SRC (set LEDVAR_PROTOCOL_DIR)" >&2
  exit 2
fi

drift=0
# The vector data files this crate mirrors (json only — the canonical form is format-independent).
for f in "$HERE"/*.json; do
  name="$(basename "$f")"
  [ "$name" = "vectors.json" ] && continue          # the golden index, maintained here
  src="$SRC/$name"
  if [ ! -f "$src" ]; then
    echo "DRIFT: $name has no counterpart in the protocol repo ($src)"; drift=1; continue
  fi
  if ! diff -q "$src" "$f" >/dev/null; then
    if [ "$WRITE" -eq 1 ]; then cp "$src" "$f"; echo "synced $name"; else echo "DRIFT: $name differs from the protocol repo"; drift=1; fi
  fi
done
# Any protocol vector missing here (new vector added upstream, not copied)? Covers the golden
# node/snapshot families AND the reject-* protection vectors (the astral lesson, in the other family).
for src in "$SRC"/node-*.json "$SRC"/snapshot-*.json "$SRC"/reject-*.json; do
  [ -e "$src" ] || continue
  name="$(basename "$src")"
  if [ ! -f "$HERE/$name" ]; then
    if [ "$WRITE" -eq 1 ]; then cp "$src" "$HERE/$name"; echo "added $name (remember to add it to vectors.json)"; else echo "DRIFT: protocol has $name but this crate does not"; drift=1; fi
  fi
done

if [ "$WRITE" -eq 0 ] && [ "$drift" -ne 0 ]; then
  echo "conformance vectors are OUT OF SYNC with the protocol repo — run: $0 --write (and update vectors.json)" >&2
  exit 1
fi
echo "conformance vectors in sync with the protocol repo."
