#!/usr/bin/env python3
"""The files a release carries beside its apps: SHA256SUMS and latest.json.

    python3 tools/scripts/release/feeds.py --tag v1.2.0 --repo owner/ownwing --dir dist [--notes-url URL]

--dir holds the release's files (the APK); this writes SHA256SUMS and latest.json into the same
folder. latest.json is read from the newest release's stable address
(https://github.com/<repo>/releases/latest/download/latest.json), which GitHub redirects to the
newest release that isn't a pre-release. Run by .github/workflows/release.yml;
tools/agent/runbooks/release.md says what each app expects.
"""
import argparse, datetime, hashlib, json, os, re, sys

FEEDS = ("SHA256SUMS", "latest.json")


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def version_code(version):
    """Android's versionCode from a semantic version: 1.2.3 -> 1002003 (pre-releases share their
    final version's code minus a hundred plus their number, so beta.2 < beta.3 < the release)."""
    m = re.match(r"^(\d+)\.(\d+)\.(\d+)(?:-[a-z]+\.?(\d+))?", version)
    if not m:
        raise SystemExit(f"feeds.py: {version} isn't a version like 1.2.3 or 1.2.3-beta.1")
    major, minor, patch, pre = m.groups()
    code = int(major) * 1_000_000 + int(minor) * 1_000 + int(patch)
    code *= 100
    return code - 100 + min(int(pre), 99) if pre else code


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tag", required=True)
    ap.add_argument("--repo", required=True, help="owner/name on GitHub")
    ap.add_argument("--dir", required=True)
    ap.add_argument("--notes-url")
    ap.add_argument("--version-code", action="store_true", help="print Android's versionCode for --tag and stop")
    a = ap.parse_args()

    version = a.tag[1:] if a.tag.startswith("v") else a.tag
    if a.version_code:
        print(version_code(version))
        return
    base = f"https://github.com/{a.repo}/releases/download/{a.tag}"
    notes = a.notes_url or f"https://github.com/{a.repo}/releases/tag/{a.tag}"
    now = datetime.datetime.now(datetime.timezone.utc)

    files = sorted(f for f in os.listdir(a.dir) if os.path.isfile(os.path.join(a.dir, f)) and f not in FEEDS)
    sums = {f: sha256(os.path.join(a.dir, f)) for f in files}
    with open(os.path.join(a.dir, "SHA256SUMS"), "w") as out:
        for f in files:
            out.write(f"{sums[f]}  {f}\n")

    def asset(*suffixes):
        hits = [f for f in files if f.lower().endswith(suffixes)]
        if len(hits) > 1:
            raise SystemExit(f"feeds.py: more than one {'/'.join(suffixes)} in {a.dir}: {hits}")
        if not hits:
            return None
        f = hits[0]
        return {"file": f, "url": f"{base}/{f}", "sha256": sums[f], "size": os.path.getsize(os.path.join(a.dir, f))}

    latest = {
        "version": version,
        "tag": a.tag,
        "published": now.strftime("%Y-%m-%dT%H:%M:%SZ"),
        "notes": notes,
        "prerelease": "-" in version,
    }
    android = asset(".apk")
    if android:
        latest["android"] = {**android, "versionCode": version_code(version)}
    with open(os.path.join(a.dir, "latest.json"), "w") as out:
        json.dump(latest, out, indent=2)
        out.write("\n")

    print(f"feeds.py: SHA256SUMS, latest.json for {a.tag} ({len(files)} file(s): {', '.join(files) or 'none'})")


if __name__ == "__main__":
    sys.exit(main())
