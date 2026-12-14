#!/bin/bash
# Upload installers to this fork's GitHub release. Nothing else.
#
# Releases carry ONLY the installer/APK assets (the maintainer's call, 2026-12-13):
# no signed update manifests, no font files, no .minisig/.sha256 sidecars.
# The app treats a missing manifest (404) as "no update offered", never an
# error (src/update.rs fetch_manifest), and downloadable fonts silently fall
# back to system fonts. The minisign keypair stays in the repo config for a
# future release that wants the manifest back.
#
#   scripts/publish-github-release.sh dist/0.1.3/atonacht-0.1.3-windows-x64-setup.exe dist/0.1.3/atonacht-0.1.3-android-arm64.apk
#
# DRY_RUN=1 prints the commands without uploading.
set -euo pipefail
cd "$(dirname "$0")/.."
[ $# -ge 1 ] || { echo "usage: $0 <package>…" >&2; exit 1; }

repo=${REPO:-pham-noah/atonacht-revival}
expected=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
tag="v$expected"

command -v gh >/dev/null || { echo "gh is not installed" >&2; exit 1; }
gh release view "$tag" -R "$repo" >/dev/null 2>&1 || {
  echo "$tag does not exist on $repo; create the release first (without assets)" >&2; exit 1; }

# gh is a native binary; under MSYS it cannot read /tmp/... paths.
topath() {
  if command -v cygpath >/dev/null 2>&1; then cygpath -m "$1"; else echo "$1"; fi
}

for file in "$@"; do
  name=$(basename "$file")
  case "$name" in
    atonacht-*-macos-arm64.zip|atonacht-*-macos-x86_64.zip|atonacht-*-windows-x64-setup.exe|atonacht-*-x86_64.AppImage|atonacht-*-android-arm64.apk) ;;
    *) echo "Unrecognised package name: $name" >&2; exit 1 ;;
  esac
  pkg_version=${name#atonacht-}; pkg_version=${pkg_version%%-*}
  [ "$pkg_version" = "$expected" ] || { echo "$name is $pkg_version but Cargo.toml says $expected" >&2; exit 1; }
  [ -f "$file" ] || { echo "Missing $file" >&2; exit 1; }
  if [ -f "$file.sha256" ]; then
    (cd "$(dirname "$file")" && shasum -a 256 -c "$name.sha256" >/dev/null) \
      || { echo "Checksum mismatch: $file" >&2; exit 1; }
  fi
  native=$(topath "$file")
  if [ -z "${DRY_RUN:-}" ]; then
    gh release upload "$tag" "$native" -R "$repo" --clobber >/dev/null
    echo "uploaded $name"
  else
    echo "gh release upload $tag $file -R $repo --clobber"
  fi
done
