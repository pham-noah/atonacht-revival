#!/usr/bin/env python3
"""Packaging: build the RustyFiles add-on zip and print the list entry for it.

RustyFiles unpacks an add-on into `<add-ons folder>\\<id>\\<version>\\` and starts
`<id>.exe` from the zip's top (docs/addons.md in gelenmedya/rustyfiles), so the zip
holds atonacht.exe at its root. No portable.txt goes in: settings must not live in
the add-on's own folder, where the next update would wipe them.

The release workflow runs this on a vX.Y.Z tag and attaches the zip to the release
with github-actions[bot]; by hand, after a build:

    python tools/package_addon.py --version 0.1.6
    python tools/package_addon.py --version 0.1.6 --dir target/dist

It never uploads, tags or pushes on its own.
"""
import argparse
import hashlib
import json
import os
import sys
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--version", required=True, help="version of the build, without v")
    ap.add_argument("--dir", default=os.path.join(ROOT, "target", "dist"),
                    help="folder holding atonacht.exe (default: target/dist)")
    ap.add_argument("--out", default=os.path.join(ROOT, "dist"))
    args = ap.parse_args()

    exe = os.path.join(args.dir, "atonacht.exe")
    if not os.path.exists(exe):
        print(f"missing build artifact: {exe}", file=sys.stderr)
        return 1
    os.makedirs(args.out, exist_ok=True)
    zipname = f"atonacht-{args.version}-x64.zip"
    zpath = os.path.join(args.out, zipname)
    with zipfile.ZipFile(zpath, "w", zipfile.ZIP_DEFLATED) as z:
        z.write(exe, "atonacht.exe")
    h = hashlib.sha256()
    with open(zpath, "rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    size = os.path.getsize(zpath)
    tag = f"v{args.version}"
    raw = f"https://raw.githubusercontent.com/pham-noah/atonacht-revival/{tag}"
    entry = {
        "id": "atonacht",
        "name": "Atonacht",
        "version": args.version,
        "license": "MIT",
        "by": "community",
        "author": "pham-noah",
        "experimental": True,
        "source": "https://github.com/pham-noah/atonacht-revival",
        "files": {
            "x64": {
                "url": f"https://github.com/pham-noah/atonacht-revival/releases/download/{tag}/{zipname}",
                "sha256": h.hexdigest(),
                "size": size,
            }
        },
        "icon": f"{raw}/assets/branding/app-icon-352.png",
        "summary": "Notes in plain Markdown folders, with to-dos, whiteboards and version history, on a native Rust window",
        "description": (
            "Atonacht keeps every note as an ordinary .md file in folders on your disk, and adds "
            "to-dos, databases, a whiteboard inside a note (.excalidraw files too), version history "
            "and the atonacht-cli command line tool that lets AI agents read and edit the same "
            "notes. Any folder on the computer can be added where it sits, and a Markdown file "
            "opened on its own is edited in place. The interface is English. What it sends over "
            "the network: web images shown in notes (Settings > Network & Privacy turns them off), "
            "the fonts it downloads when a whiteboard needs its Chinese, Japanese or Korean "
            "handwriting or a document font is chosen, GitHub sync to a repository you set up, "
            "and the update check (off while RustyFiles runs it, since RustyFiles updates it). "
            "Version 0.1.6 is the current release."
        ),
        "usage": (
            "Install it and press Open: Atonacht opens on a notes folder in Documents with a Getting "
            "started guide, or on your library if you used it before. Add folders from the File "
            "menu. Settings live in Settings and in the library's .atonacht folder; notes stay as "
            "plain files where you keep them."
        ),
        "screenshots": [
            f"{raw}/docs/screenshots/addon-home-dark.png",
            f"{raw}/docs/screenshots/addon-home-light.png",
        ],
        "uninstall": "--uninstall",
    }
    print(json.dumps(entry, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
