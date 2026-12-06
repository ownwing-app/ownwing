#!/usr/bin/env python3
"""The files a release carries beside its apps: SHA256SUMS, latest.json and the Mac's appcast.xml.

    python3 tools/scripts/release/feeds.py --tag v1.2.0 --repo owner/ownwing --dir dist \
        [--sparkle dist/sparkle.txt] [--mac-min 14.0] [--notes-url URL]

--dir holds the release's files (the APK, the .dmg, the Windows installer); this writes
SHA256SUMS, latest.json and, when --sparkle names the Mac job's `sign_update` output, appcast.xml
into the same folder. The apps read the feeds from the newest release's stable address
(https://github.com/<repo>/releases/latest/download/latest.json and appcast.xml), which GitHub
redirects to the newest release that isn't a pre-release. Run by .github/workflows/release.yml;
tools/agent/runbooks/release.md says what each app expects.
"""
import argparse, datetime, email.utils, hashlib, json, os, re, sys
from xml.sax.saxutils import escape

FEEDS = ("SHA256SUMS", "latest.json", "appcast.xml", "sparkle.txt")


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
    ap.add_argument("--sparkle", help="the Mac job's sign_update output (sparkle:edSignature=… length=…)")
    ap.add_argument("--mac-min", default="14.0", help="the Mac app's minimum macOS")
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
    windows = asset(".exe", ".msi", ".msix")
    if windows:
        latest["windows"] = windows
    mac = asset(".dmg")
    if mac:
        latest["mac"] = {**mac, "appcast": f"https://github.com/{a.repo}/releases/latest/download/appcast.xml"}
    with open(os.path.join(a.dir, "latest.json"), "w") as out:
        json.dump(latest, out, indent=2)
        out.write("\n")

    if a.sparkle:
        if not mac:
            raise SystemExit("feeds.py: --sparkle given but no .dmg in " + a.dir)
        sig = open(a.sparkle).read()
        m = re.search(r'sparkle:edSignature="([^"]+)"', sig)
        if not m:
            raise SystemExit(f"feeds.py: no sparkle:edSignature in {a.sparkle}")
        appcast = f"""<?xml version="1.0" encoding="utf-8"?>
<rss version="2.0" xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle" xmlns:dc="http://purl.org/dc/elements/1.1/">
  <channel>
    <title>OwnWing</title>
    <link>{escape(f"https://github.com/{a.repo}/releases")}</link>
    <description>OwnWing for Mac, downloaded from GitHub</description>
    <language>en</language>
    <item>
      <title>OwnWing {escape(version)}</title>
      <pubDate>{email.utils.format_datetime(now)}</pubDate>
      <sparkle:version>{version_code(version)}</sparkle:version>
      <sparkle:shortVersionString>{escape(version)}</sparkle:shortVersionString>
      <sparkle:minimumSystemVersion>{escape(a.mac_min)}</sparkle:minimumSystemVersion>
      <sparkle:releaseNotesLink>{escape(notes)}</sparkle:releaseNotesLink>
      <enclosure url="{escape(mac['url'])}" length="{mac['size']}" type="application/octet-stream" sparkle:edSignature="{escape(m.group(1))}"/>
    </item>
  </channel>
</rss>
"""
        with open(os.path.join(a.dir, "appcast.xml"), "w") as out:
            out.write(appcast)

    made = ["SHA256SUMS", "latest.json"] + (["appcast.xml"] if a.sparkle else [])
    print(f"feeds.py: {', '.join(made)} for {a.tag} ({len(files)} file(s): {', '.join(files) or 'none'})")


if __name__ == "__main__":
    sys.exit(main())
