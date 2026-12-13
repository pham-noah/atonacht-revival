#!/bin/bash
# Publish update artifacts for this fork's GitHub Releases.
#
# The app's updater (src/update.rs) fetches
#   https://github.com/pham-noah/atonacht-revival/releases/latest/download/update-<platform>.json
# validates that the manifest's URL is under releases/download/v<version>/ and ends
# with package_name(version, platform), then verifies the manifest's minisign
# signature against packaging/update-key.pub with the file name as trusted comment.
#
# For each package passed: sign it with MINISIGN_KEY (default ~/.minisign/atonacht.key,
# password from MINISIGN_PASSWORD env or interactive prompt), upload the package,
# its .minisig, the manifest, and any staged fonts to the v<version> GitHub release.
# Manifest last: running copies see the new version only once the package exists.
#
#   scripts/publish-github-release.sh dist/0.1.2/atonacht-0.1.2-windows-x64-setup.exe
#
# DRY_RUN=1 prints the commands without signing or uploading.
set -euo pipefail
export PYTHONIOENCODING=utf-8
cd "$(dirname "$0")/.."
[ $# -ge 1 ] || { echo "usage: $0 <package>…" >&2; exit 1; }

repo=${REPO:-pham-noah/atonacht-revival}
packages_url="https://github.com/$repo/releases/download"
key=${MINISIGN_KEY:-$HOME/.minisign/atonacht.key}
pub=packaging/update-key.pub
expected=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
version=$expected
tag="v$version"
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT

command -v gh >/dev/null || { echo "gh is not installed" >&2; exit 1; }
command -v minisign >/dev/null || { echo "minisign is not installed" >&2; exit 1; }
[ -f "$key" ] || { echo "Missing signing key $key (set MINISIGN_KEY)" >&2; exit 1; }
grep -qE '^[A-Za-z0-9+/]{40,}={0,2}$' "$pub" || { echo "$pub has no public key yet" >&2; exit 1; }

# minisign on Windows needs native paths; convert when running under MSYS/Cygwin.
topath() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else echo "$1"; fi
}
key_path=$(topath "$key")
pub_path=$(topath "$pub")

gh release view "$tag" -R "$repo" >/dev/null 2>&1 || {
  echo "$tag does not exist on $repo; create the release first (without assets)" >&2; exit 1; }

if [ -z "${MINISIGN_PASSWORD:-}" ] && [ -z "${DRY_RUN:-}" ]; then
  echo "minisign key password:" >&2
  IFS= read -rs MINISIGN_PASSWORD || true
fi

sign() {  # file trusted-comment signature-out
  local msg out
  msg=$(topath "$1"); out=$(topath "$3")
  if [ -z "${DRY_RUN:-}" ]; then
    if [ -n "${MINISIGN_PASSWORD:-}" ]; then
      printf '%s' "$MINISIGN_PASSWORD" | minisign -S -s "$key_path" -m "$msg" -x "$out" -t "$2" -W >/dev/null
    else
      minisign -S -s "$key_path" -m "$msg" -x "$out" -t "$2" >/dev/null
    fi
    minisign -V -q -p "$pub_path" -m "$msg" -x "$out" \
      || { echo "$(basename "$1"): signature does not match $pub" >&2; exit 1; }
  else
    echo "minisign -S -s $key -m $1 -x $3 -t $2"; : > "$3"
  fi
}

upload() {  # file (MSYS path ok; converted for the native gh binary)
  local native
  native=$(topath "$1")
  if [ -z "${DRY_RUN:-}" ]; then
    gh release upload "$tag" "$native" -R "$repo" --clobber >/dev/null
    echo "uploaded $(basename "$1")"
  else
    echo "gh release upload $tag $1 -R $repo --clobber"
  fi
}

# Fonts: the app fetches them from releases/latest/download/fonts/<name> (src/font_downloads.rs).
# Font files are content-addressed by hash, so uploading with every release is idempotent.
# stage.py exits nonzero when nothing needed staging; it still writes the list.
font_stage="$work/fonts"
font_stage_native=$(topath "$font_stage")
python3 tools/fonts/stage.py --out "$font_stage_native" --official >"$work/fonts.txt" 2>/dev/null || true
if [ -s "$work/fonts.txt" ]; then
  while IFS=$'\t' read -r f _size; do
    [ -n "$f" ] || continue
    local_file="$font_stage_native/$f"
    [ -f "$local_file" ] && upload "$local_file"
  done < "$work/fonts.txt"
  (cd "$font_stage" && ls ./*-LICENSE.txt 2>/dev/null) | while IFS= read -r f; do
    upload "$font_stage/${f#./}"
  done
fi

for file in "$@"; do
  name=$(basename "$file")
  case "$name" in
    atonacht-*-macos-arm64.zip)       platform=macos-arm64 ;;
    atonacht-*-macos-x86_64.zip)      platform=macos-x86_64 ;;
    atonacht-*-windows-x64-setup.exe) platform=windows-x64 ;;
    atonacht-*-x86_64.AppImage)       platform=linux-x86_64 ;;
    atonacht-*-android-arm64.apk)     platform= ;;
    *) echo "Unrecognised package name: $name" >&2; exit 1 ;;
  esac
  pkg_version=${name#atonacht-}; pkg_version=${pkg_version%%-*}
  [ "$pkg_version" = "$expected" ] || { echo "$name is $pkg_version but Cargo.toml says $expected" >&2; exit 1; }
  [ -f "$file" ] || { echo "Missing $file" >&2; exit 1; }
  if [ -f "$file.sha256" ]; then
    (cd "$(dirname "$file")" && shasum -a 256 -c "$name.sha256" >/dev/null) \
      || { echo "Checksum mismatch: $file" >&2; exit 1; }
  fi
  file_path=$(topath "$file")
  sig="$work/$name.minisig"
  sign "$file_path" "$name" "$sig"
  upload "$file"
  upload "$sig"
  [ -f "$file.sha256" ] && upload "$file.sha256"
  if [ -z "$platform" ]; then
    echo "$name: download only (no updater on this platform)"; continue
  fi
  size=$(stat -c %s "$file" 2>/dev/null || stat -f %z "$file")
  manifest="$work/update-$platform.json"
  manifest_native=$(topath "$manifest")
  sig_native=$(topath "$sig")
  python3 - "$version" "$packages_url/$tag/$name" "$size" "$sig_native" > "$manifest" <<'PYTHON'
import json, sys
version, url, size, sig = sys.argv[1:]
print(json.dumps({"version": version, "url": url, "size": int(size), "signature": open(sig).read()}, indent=2))
PYTHON
  # Last: running copies see the new version only once the package it points at is served.
  upload "$manifest_native"
  echo "$tag/$name ($size bytes); update-$platform.json -> $version"
done
