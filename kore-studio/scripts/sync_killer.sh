#!/usr/bin/env bash
# Vendor the scene crates from a Killer checkout (private repo, so no git dependency).
#
#   scripts/sync_killer.sh sync  <killer-checkout>   copy killer-scene and killer-scene-vm at the checkout's HEAD,
#                                                     record the SHA in kore-studio/killer-scene.rev
#   scripts/sync_killer.sh check <killer-checkout>   FAIL (exit 1) if the vendored copy differs from the Killer
#                                                     checkout at the recorded rev (drift check)
#
# The copy comes from `git archive <sha>` (committed content only; a dirty checkout is refused for sync).
# Comparisons ignore CR so Windows checkouts compare equal. Studio-side killer/ and examples/ must also equal
# the crate content (crates/killer-scene-vm/content/{killer,examples}); they are used by other studio crates.
set -euo pipefail
mode="${1:-}"; src="${2:-}"
[ -n "$mode" ] && [ -e "$src/.git" ] || { echo "usage: $0 sync|check <killer-checkout>" >&2; exit 2; }
here="$(cd "$(dirname "$0")/.." && pwd)"      # .../kore-studio
rev_file="$here/killer-scene.rev"
crates=(killer-scene killer-scene-vm)
tmp="$(mktemp -d)"; trap 'rm -rf "$tmp"' EXIT

if [ "$mode" = sync ]; then
  [ -z "$(git -C "$src" status --porcelain -- crates)" ] || { echo "FAIL: $src/crates has uncommitted changes" >&2; exit 1; }
  sha="$(git -C "$src" rev-parse HEAD)"
elif [ "$mode" = check ]; then
  sha="$(tr -d ' \r\n' < "$rev_file")"
  git -C "$src" cat-file -e "$sha^{commit}" 2>/dev/null || { echo "FAIL: rev $sha not found in $src" >&2; exit 1; }
else
  echo "unknown mode $mode" >&2; exit 2
fi

git -C "$src" archive "$sha" -- crates/killer-scene crates/killer-scene-vm | tar -x -C "$tmp"

if [ "$mode" = sync ]; then
  for c in "${crates[@]}"; do rm -rf "$here/crates/$c"; cp -r "$tmp/crates/$c" "$here/crates/$c"; done
  echo "$sha" > "$rev_file"
  echo "synced killer-scene + killer-scene-vm at $sha"
fi

bad=0
for c in "${crates[@]}"; do
  if ! diff -r --strip-trailing-cr "$tmp/crates/$c" "$here/crates/$c" > "$tmp/d.txt"; then
    echo "FAIL: crates/$c differs from Killer $sha" >&2; head -n 10 "$tmp/d.txt" >&2; bad=1
  fi
done
for d in killer examples; do
  if ! diff -r --strip-trailing-cr "$tmp/crates/killer-scene-vm/content/$d" "$here/$d" > "$tmp/d.txt"; then
    echo "FAIL: $d/ differs from the vendored content/$d (Killer $sha)" >&2; head -n 10 "$tmp/d.txt" >&2; bad=1
  fi
done
[ "$bad" = 0 ] || exit 1
echo "OK: vendored copy equals Killer $sha"
