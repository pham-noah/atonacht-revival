#!/usr/bin/env python3
"""Checks in three tiers, shared by macOS, Windows and Linux; run inside the platform build environment.

  check.py --dev [FILTER]  while working: clippy when Rust changed (FILTER: also the tests whose names
                           contain it). Seconds to a minute once warm.
  check.py [--base REV]    before pushing to main (the pre-push hook runs this): what the files changed since
                           REV (default: where HEAD left origin/main) need: clippy and the workspace's tests in
                           the `quick` profile and the guide round trips. One to two minutes once warm;
                           the nightly full CI covers the rest.
  check.py --full          before a release and on CI: everything, release profile, both feature sets;
                           locally also FDL_FUZZ_SEEDS=2000 random_edits.
"""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import time

os.chdir(Path(__file__).resolve().parent.parent)
ap = argparse.ArgumentParser()
ap.add_argument("--full", action="store_true")
ap.add_argument("--dev", nargs="?", const="", metavar="FILTER")
ap.add_argument("--base")
args = ap.parse_args()

# A failing step doesn't stop the rest: every step runs, then the failed ones are listed with the time each took.
failed, times = [], []
def run(cmd, env=None, cwd=None):
    start = time.monotonic()
    ok = subprocess.run(cmd, env=env, cwd=cwd).returncode == 0
    times.append((time.monotonic() - start, " ".join(cmd)))
    if not ok: failed.append(" ".join(cmd))
    return ok
def cargo(*a, env=None): return run(["cargo", *a], env=env)

def guide_assets():
    source, bundled = Path("shared-mock/guides/assets"), Path("shared-mock/library/.assets/guides")
    for image in source.rglob("*"):
        if image.is_file():
            target = bundled / image.relative_to(source)
            if not target.is_file() or target.read_bytes() != image.read_bytes():
                failed.append(f"Bundled guide asset is stale: {target}")

def round_trips(profile, pkgs):
    # pkgs: the same set as the tests before, or cargo resolves other features and builds core again.
    for library in ["shared-mock/library", "shared-mock/library-zh", "shared-mock/library-ko"]:
        cargo("test", *profile, "--locked", "--no-fail-fast", *pkgs, "library_round_trips", "--", "--ignored",
              env={**os.environ, "FDL_ROUNDTRIP_DIR": str(Path(library).resolve())})

def installed(target):
    try: return target in subprocess.run(["rustup", "target", "list", "--installed"], capture_output=True, text=True).stdout.split()
    except OSError: return False
def report():
    for t, cmd in sorted(times, reverse=True)[:6]: print(f"  {t:6.0f}s  {cmd}", file=sys.stderr)
    if failed:
        print("\nFailed:\n" + "\n".join(f"  {f}" for f in failed), file=sys.stderr)
        sys.exit(1)
    print("All checks passed")
    sys.exit(0)

if args.full:
    cargo("test", "--release", "--workspace", "--locked", "--no-fail-fast")
    # tools/vendor-sync is its own workspace (the patch series tool, vendor/PATCHES.md); a cold build takes seconds.
    cargo("test", "--locked", "--manifest-path", "tools/vendor-sync/Cargo.toml", "--target-dir", "target/tools", "--no-fail-fast")
    round_trips(["--release"], ["--workspace"])
    guide_assets()
    cargo("clippy", "--release", "--workspace", "--locked", "--all-targets", "--", "-D", "warnings")
    # The harness build (script driver compiled in) must stay clean too.
    cargo("clippy", "--release", "--workspace", "--locked", "--all-targets", "--features", "devtools", "--", "-D", "warnings")
    # CI runs its own longer fuzz steps; a release checked here also gets the long edit fuzz.
    if not os.environ.get("CI"):
        cargo("test", "--release", "--workspace", "--locked", "random_edits", env={**os.environ, "FDL_FUZZ_SEEDS": os.environ.get("FDL_FUZZ_SEEDS", "2000")})
    report()

# --- The quick tiers: pick the checks from the files changed since the base. ---
def git(*a): return subprocess.run(["git", *a], capture_output=True, text=True).stdout.strip()
base = args.base or git("merge-base", "HEAD", "origin/main") or git("merge-base", "HEAD", "main")
if not base: sys.exit("check.py: no base to compare with (pass --base REV, or --full)")
changed = set(git("diff", "--name-only", base).splitlines()) | set(git("ls-files", "--others", "--exclude-standard").splitlines())
changed.discard("")

ALL = ["fdl_core", "atonacht", "atonacht_cli"]
crates, guides, vendor_sync = set(), False, False
for f in changed:
    top = f.split("/")[0]
    if top == "shared-mock": crates |= {"atonacht", "fdl_core"}; guides = True  # build.rs embeds the guides
    elif f.endswith(".md") or top in ("docs", "site", "services", ".github", "marketing"): pass
    elif f.startswith("crates/core/"): crates |= set(ALL); guides = True
    elif f.startswith("crates/cli/"): crates.add("atonacht_cli")
    elif top in ("src", "tests", "assets") or f == "build.rs": crates.add("atonacht")
    elif f.startswith("tools/vendor-sync/"): vendor_sync = True
    elif top in ("tools", "scripts") and f not in ("scripts/check.py", "scripts/check.sh"): pass
    # The toolchain, the lockfile, the vendored crates, this script: everything.
    elif top in ("vendor", "Cargo.toml", "Cargo.lock", "clippy.toml", "rust-toolchain.toml", ".cargo", "scripts"):
        crates |= set(ALL); guides = True
    else: crates |= {"atonacht", "fdl_core", "atonacht_cli"}  # anything else may be compiled in (packaging/, skills/…)
print(f"check: {len(changed)} files changed since {base[:8]} → {', '.join(sorted(crates)) or 'no Rust'}"
      + (", guides" if guides else ""), file=sys.stderr)

# The `quick` profile (Cargo.toml): the workspace at opt-level 1 and incremental, dependencies optimised.
profile = ["--profile", "quick"]
# Any Rust change builds and tests the whole workspace: a subset (-p) resolves other features, and each subset
# keeps its own builds of core and the shared dependencies, rebuilt when it next runs after a change to core
# (a minute each time); the tests themselves take under a minute.
pkgs = ["--workspace"]
# One feature set: devtools is a superset (two cfg(not(devtools)) lines; the full tier lints both).
features = ["--features", "atonacht/devtools"]
if crates:
    cargo("clippy", *profile, "--locked", *pkgs, "--all-targets", *features, "--", "-D", "warnings")
if args.dev is not None:
    if crates and args.dev: cargo("test", *profile, "--locked", "--no-fail-fast", *pkgs, args.dev)
    report()
if crates: cargo("test", *profile, "--locked", "--no-fail-fast", *pkgs)
if guides: round_trips(profile, pkgs)
guide_assets()
if vendor_sync:
    cargo("test", "--locked", "--manifest-path", "tools/vendor-sync/Cargo.toml", "--target-dir", "target/tools", "--no-fail-fast")
report()
