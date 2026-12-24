"""「Atonacht Notes (2)」 on an iPhone becomes 「Atonacht Notes」 when nothing would be lost (iOS simulator, staging).

What a phone saw: a 「Atonacht Notes」 of its own (an older build's), and the account's 「Atonacht Notes」 came
down beside it as 「Atonacht Notes (2)」. Build for the simulator against staging first:

  ATONACHT_CLOUD_API=https://staging.api.atonacht.example IPHONEOS_DEPLOYMENT_TARGET=17.0 cargo build -p atonacht --target aarch64-apple-ios-sim
  cargo build --release -p atonacht_cli
  ATONACHT_CLOUD_TEST_SECRET=… python3 tools/harness/ios_cloud_twins.py [same|differs] [--device 'iPhone 17 Pro']

The app is installed afresh (its data goes) on a booted simulator. A first computer (the `atonacht` CLI)
puts its 「Atonacht Notes」 in the cloud; the phone's Documents get a 「Atonacht Notes」 holding the same page
(and in `differs` one more), and a session for the same test account in a ATONACHT_CLOUD_HOME in the
app's container (made with the CLI: no sign-in to tap). Launched, the phone takes every folder of the
account (`join_all`), so the cloud's comes down as 「Atonacht Notes (2)」; once it has synced:

  same    the phone's own is put away (ATONACHT_REMOVED_DIR in the container), the cloud's takes the
          name, stays on, and syncs on: a page put in afterwards reaches the first computer;
  differs both stay, and the log says which file is only on the phone.
"""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
import uuid
from hlib import scratch_dir

here = Path(__file__).resolve().parent
repo = here.parent.parent
secret = os.environ.get("ATONACHT_CLOUD_TEST_SECRET")
if not secret: sys.exit("ATONACHT_CLOUD_TEST_SECRET is needed (staging's test sign-in)")
API = "https://staging.api.atonacht.example"
BUNDLE = "com.phamnoah.atonacht"
PNG = bytes([0x89, 80, 78, 71, 13, 10, 26, 10, 1, 2, 3])
ap = argparse.ArgumentParser()
ap.add_argument("cases", nargs="*", default=["same", "differs"])
ap.add_argument("--device", default="iPhone 17 Pro")
ap.add_argument("--bin", default=str(repo / "target" / "aarch64-apple-ios-sim" / "debug" / "atonacht"))
ap.add_argument("--cli", default=str(repo / "target" / "release" / "atonacht"))
args = ap.parse_args()


def sh(*a, **k): return subprocess.run(a, check=True, capture_output=True, text=True, **k).stdout


def atonacht(env, *a):
    r = subprocess.run([args.cli, *a], env=env, capture_output=True, text=True, timeout=180)
    assert r.returncode == 0, f"atonacht {' '.join(a)}: {r.stdout}{r.stderr}"
    return r.stdout


def bundle(work):
    """The app as packaging/ios/simulator.sh puts it together."""
    app = work / "Atonacht.app"
    app.mkdir()
    shutil.copy(args.bin, app / "atonacht")
    xc = {l.split("=", 1)[0].strip(): l.split("=", 1)[1].strip() for l in (repo / "packaging/ios/Config/Base.xcconfig").read_text().splitlines() if "=" in l and not l.startswith("//")}
    plist = (repo / "packaging/ios/Info.plist").read_text().replace("$(MARKETING_VERSION)", xc.get("MARKETING_VERSION", "1")).replace("$(CURRENT_PROJECT_VERSION)", "1").replace("$(GOOGLE_IOS_CLIENT_ID)", xc.get("GOOGLE_IOS_CLIENT_ID", ""))
    (app / "Info.plist").write_text(plist)
    shutil.copy(repo / "packaging/ios/PrivacyInfo.xcprivacy", app)
    subprocess.run([str(repo / "packaging/ios/icons.sh"), str(app)], check=True, capture_output=True)
    sh("codesign", "--force", "--sign", "-", str(app))
    return app


def case(name, dev):
    work = scratch_dir(f"atonacht-ios-twins-{name}-").resolve()
    email = f"ios-twins-{uuid.uuid4().hex[:10]}@test.atonacht.example"
    common = {"PATH": "/usr/bin:/bin", "ATONACHT_CLOUD_API": API, "ATONACHT_CLOUD_TEST_SECRET": secret, "ATONACHT_CLOUD_TEST_EMAIL": email}
    if "TMPDIR" in os.environ: common["TMPDIR"] = os.environ["TMPDIR"]
    # The first computer's 「Atonacht Notes」, in the cloud.
    first = work / "first" / "Atonacht Notes"
    (first / ".assets").mkdir(parents=True)
    (first / "周报.md").write_text("# 周报\n\n本周\n")
    (first / ".assets" / "p.png").write_bytes(PNG)
    (work / "first-folders.json").write_text(json.dumps({"v": 1, "folders": [{"key": "k-first", "path": str(first), "added": 1}]}))
    (work / "first-home").mkdir()
    a = dict(common, HOME=str(work / "first-home"), ATONACHT_CLOUD_HOME=str(work / "first-cloud"), ATONACHT_HOME=str(first), ATONACHT_FOLDERS=str(work / "first-folders.json"))
    atonacht(a, "sync", "login")
    library = json.loads(atonacht(a, "sync", "on", str(first), "--json").strip().splitlines()[-1])["library"]
    # The phone, afresh: its own 「Atonacht Notes」 and a session in its container.
    subprocess.run(["xcrun", "simctl", "terminate", dev, BUNDLE], capture_output=True)
    subprocess.run(["xcrun", "simctl", "uninstall", dev, BUNDLE], capture_output=True)
    sh("xcrun", "simctl", "install", dev, str(bundle(work)))
    box = Path(sh("xcrun", "simctl", "get_app_container", dev, BUNDLE, "data").strip())
    docs = box / "Documents"
    mine = docs / "Atonacht Notes"
    mine.mkdir(parents=True, exist_ok=True)
    (mine / "周报.md").write_text("# 周报\n\n本周\n")
    if name == "differs": (mine / "只在这里.md").write_text("# 只在这里\n")
    cloud, removed = box / "tmp" / "cloud", box / "tmp" / "removed"
    atonacht(dict(common, HOME=str(work / "first-home"), ATONACHT_CLOUD_HOME=str(cloud), ATONACHT_HOME=str(work / "unused")), "sync", "login")
    env = dict(os.environ, SIMCTL_CHILD_ATONACHT_CLOUD_HOME=str(cloud), SIMCTL_CHILD_ATONACHT_REMOVED_DIR=str(removed), SIMCTL_CHILD_ATONACHT_LANG="en")
    log = open(work / "console.log", "w")
    proc = subprocess.Popen(["xcrun", "simctl", "launch", "--console-pty", "--terminate-running-process", dev, BUNDLE], env=env, stdout=log, stderr=subprocess.STDOUT)
    want = "holds nothing" if name == "same" else "both kept"
    end = time.time() + 120
    while time.time() < end and want not in (work / "console.log").read_text(errors="replace"): time.sleep(1)
    time.sleep(6)
    sh("xcrun", "simctl", "io", dev, "screenshot", str(work / "after.png"))
    text = (work / "console.log").read_text(errors="replace")
    tops = sorted(p.name for p in docs.iterdir() if not p.name.startswith("."))
    try:
        if name == "same":
            assert "holds nothing" in text, [l for l in text.splitlines() if "cloud" in l][-10:]
            assert tops == ["Atonacht Notes"], tops
            gone = list(removed.iterdir())
            assert len(gone) == 1 and (gone[0] / "周报.md").read_text() == "# 周报\n\n本周\n", gone
            assert (mine / ".assets" / "p.png").read_bytes() == PNG
            links = json.loads(next(cloud.rglob("config.json")).read_text())["folders"]
            assert [(Path(l["path"]).resolve(), l.get("paused", False)) for l in links if l["library"] == library] == [(mine.resolve(), False)], links
            # Syncs on from there: a page put in on the phone reaches the first computer.
            (mine / "之后.md").write_text("# 之后\n")
            for _ in range(30):
                time.sleep(2)
                atonacht(a, "sync", "now")
                if (first / "之后.md").exists(): break
            assert (first / "之后.md").read_text() == "# 之后\n", "the page put in afterwards never reached the cloud"
        else:
            assert "both kept: 1 differ (只在这里.md)" in text, [l for l in text.splitlines() if "cloud" in l][-10:]
            assert tops == ["Atonacht Notes", "Atonacht Notes (2)"], tops
            assert (mine / "只在这里.md").exists() and not removed.exists()
    finally:
        subprocess.run(["xcrun", "simctl", "terminate", dev, BUNDLE], capture_output=True)
        proc.terminate()
    print(f"ok {name}: {work} (screenshot after.png)")


dev = next((l.split("(")[1].split(")")[0] for l in sh("xcrun", "simctl", "list", "devices", "booted").splitlines() if l.strip().startswith(args.device + " (")), None)
if not dev: sys.exit(f"{args.device} is not booted")
for c in args.cases: case(c, dev)
