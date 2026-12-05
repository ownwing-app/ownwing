#!/usr/bin/env python3
"""Made-up demo data for an OwnWing install: photos, files, events, reminders, contacts and notes.

    ./ownwing demo [--user alice] [--all] [--force]      (it calls this with the install's folders)

Everything is invented (alice, bob@example.com, 555-01xx numbers); the photos are the CC0 demo
library of the website (docs/site/public/photos, credits in docs/site/public/shots/credits.txt).

Where each app's data goes, the apps' own storage (tools/agent/design/workspace.md):
  Photos     <users>/<user>/Photos/Demo/            plain files Photos scans
  Files      <users>/<user>/Documents/…             the drive is the folder
  Calendar   <users>/<user>/Calendar/<calendar>/    one .ics per event
  Reminders  <users>/<user>/Calendar/<list>/        one .ics (VTODO) per reminder
  Contacts   <users>/<user>/Contacts/<book>/        one .vcf per card
  Notes      <users>/<user>/Documents/Notes/        Markdown, for Notes' Markdown import (Notes keeps
                                                     its notes in a database)
An app that ships its own loader, an executable apps/<app>/demo/load, is called instead of the
built-in one for its data (calendar covers Reminders too): `load --users <dir> --user <name>
--data <OWNWING_DATA> --url <its address>`, made-up content only, the same guard.

The guard: it refuses when any person's folder already holds a file it didn't write (real data),
unless --force. What it wrote is listed in <users>/<user>/.ownwing-demo, so it can run again.
"""
import argparse, datetime as dt, json, os, shutil, subprocess, sys, uuid

MARK = ".ownwing-demo"
# the profile each part needs (files is always there); --all writes them all
PARTS = {"photos": "photos", "files": None, "calendar": "calendar", "reminders": "calendar",
         "contacts": "contacts", "notes": "notes"}
HOOK_APP = {"photos": "photos", "files": "files", "calendar": "calendar", "reminders": "calendar",
            "contacts": "contacts", "notes": "notes"}


def uid(seed):
    return str(uuid.uuid5(uuid.NAMESPACE_URL, "https://ownwing.app/demo/" + seed))


def ics(component):
    body = "\r\n".join(component)
    return ("BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//OwnWing//Demo//EN\r\nCALSCALE:GREGORIAN\r\n"
            f"{body}\r\nEND:VCALENDAR\r\n")


def stamp(t):
    return t.strftime("%Y%m%dT%H%M%S")


def events(today):
    """(calendar, name, ics text): a week around today, so every view has something in it."""
    monday = today - dt.timedelta(days=today.weekday())
    at = lambda day, h, m=0: dt.datetime.combine(monday + dt.timedelta(days=day), dt.time(h, m))
    now = stamp(dt.datetime.now(dt.timezone.utc).replace(tzinfo=None)) + "Z"
    rows = [
        ("Home", "Swimming lesson", at(1, 17, 30), at(1, 18, 30), "Community pool", "RRULE:FREQ=WEEKLY;BYDAY=TU"),
        ("Home", "Dinner with Bob and Carol", at(4, 19), at(4, 21, 30), "12 Example Street", None),
        ("Home", "Farmers' market", at(5, 9), at(5, 10, 30), "Market square", None),
        ("Home", "Call Grandma", at(6, 11), at(6, 11, 30), None, "RRULE:FREQ=WEEKLY;BYDAY=SU"),
        ("Work", "Team planning", at(0, 9, 30), at(0, 10, 30), "Room 2", "RRULE:FREQ=WEEKLY;BYDAY=MO"),
        ("Work", "Lunch with Dan", at(2, 12, 30), at(2, 13, 30), "Corner café", None),
        ("Work", "Design review", at(3, 14), at(3, 15), None, None),
    ]
    out = []
    for cal, title, start, end, where, rule in rows:
        u = uid(f"event/{title}")
        lines = ["BEGIN:VEVENT", f"UID:{u}", f"DTSTAMP:{now}", f"DTSTART:{stamp(start)}", f"DTEND:{stamp(end)}",
                 f"SUMMARY:{title}"]
        if where:
            lines.append(f"LOCATION:{where}")
        if rule:
            lines.append(rule)
        lines += ["BEGIN:VALARM", "ACTION:DISPLAY", f"DESCRIPTION:{title}", "TRIGGER:-PT15M", "END:VALARM", "END:VEVENT"]
        out.append((cal, f"{u}.ics", ics(lines)))
    # an all-day, multi-day trip next month
    trip = monday + dt.timedelta(days=30)
    u = uid("event/Trip to the lake")
    out.append(("Home", f"{u}.ics", ics(["BEGIN:VEVENT", f"UID:{u}", f"DTSTAMP:{now}",
                                          f"DTSTART;VALUE=DATE:{trip:%Y%m%d}", f"DTEND;VALUE=DATE:{trip + dt.timedelta(days=3):%Y%m%d}",
                                          "SUMMARY:Trip to the lake", "LOCATION:Lakeside cabin", "END:VEVENT"])))
    return out


def reminders(today):
    now = stamp(dt.datetime.now(dt.timezone.utc).replace(tzinfo=None)) + "Z"
    rows = [
        ("Groceries", "Lemons", None, 0, False), ("Groceries", "Pasta", None, 0, False),
        ("Groceries", "Parmesan", None, 0, False), ("Groceries", "Coffee beans", None, 0, True),
        ("To do", "Renew the library card", today, 1, False),
        ("To do", "Book the car's service", today + dt.timedelta(days=2), 5, False),
        ("To do", "Water the plants", today, 0, False),
        ("To do", "Send the lake photos to Carol", today + dt.timedelta(days=1), 0, False),
    ]
    out = []
    for lst, title, due, prio, done in rows:
        u = uid(f"todo/{lst}/{title}")
        lines = ["BEGIN:VTODO", f"UID:{u}", f"DTSTAMP:{now}", f"SUMMARY:{title}",
                 f"STATUS:{'COMPLETED' if done else 'NEEDS-ACTION'}"]
        if due:
            lines.append(f"DUE;VALUE=DATE:{due:%Y%m%d}")
        if prio:
            lines.append(f"PRIORITY:{prio}")
        if lst == "To do" and title.startswith("Water"):
            lines.append("RRULE:FREQ=WEEKLY")
        lines.append("END:VTODO")
        out.append((lst, f"{u}.ics", ics(lines)))
    return out


def contacts():
    people = [
        ("Bob", "Martin", "bob@example.com", "+1 555 0101", "Example Bakery", "1984-05-12"),
        ("Carol", "Nguyen", "carol@example.com", "+1 555 0102", None, "1990-11-03"),
        ("Dan", "Okafor", "dan@example.org", "+1 555 0103", "Example Studio", None),
        ("Erin", "Silva", "erin@example.net", "+1 555 0104", None, "1988-02-27"),
        ("Frank", "Rossi", "frank@example.com", "+1 555 0105", "Example Garage", None),
        ("Grace", "Kim", "grace@example.org", "+1 555 0106", "City Library", "1995-07-19"),
    ]
    out = []
    for first, last, mail, tel, org, bday in people:
        u = uid(f"contact/{first} {last}")
        lines = ["BEGIN:VCARD", "VERSION:3.0", f"UID:{u}", f"N:{last};{first};;;", f"FN:{first} {last}",
                 f"EMAIL;TYPE=INTERNET,HOME:{mail}", f"TEL;TYPE=CELL:{tel}"]
        if org:
            lines.append(f"ORG:{org}")
        if bday:
            lines.append(f"BDAY:{bday}")
        lines.append("END:VCARD")
        out.append(("contacts", f"{u}.vcf", "\r\n".join(lines) + "\r\n"))
    return out


FILES = {
    "Documents/Welcome to OwnWing.md": """# Welcome to OwnWing

This is demo data: made-up files, photos, events, reminders, contacts and notes, so you can look
around before you bring your own. Everything here belongs to Alice, who doesn't exist.

- Photos: a few landscapes in Photos › Demo (public-domain pictures)
- Calendar: a week of plans, a trip next month
- Reminders: Groceries and To do
- Contacts: Bob, Carol, Dan, Erin, Frank and Grace

Delete it whenever you like: it's ordinary files in your folder.
""",
    "Documents/Recipes/Lemon pasta.md": """# Lemon pasta

For two. 15 minutes.

- 200 g spaghetti
- 1 lemon, zest and juice
- 40 g parmesan, grated
- olive oil, black pepper

1. Cook the pasta; keep a cup of its water.
2. Toss with the zest, juice, cheese and a splash of the water until glossy.
3. Pepper, oil, eat.
""",
    "Documents/Trips/Lake packing list.md": """# Lake packing list

- [ ] Swimsuits and towels
- [ ] Hiking boots
- [ ] Board games
- [x] Book the cabin
- [ ] Charger for the camera
""",
    "Documents/Home/Guest Wi-Fi.txt": "Network: Example-Guest\nPassword: made-up-for-the-demo\n",
    "Documents/Home/Budget 2027.csv": "Month,Groceries,Rent,Fun\nJanuary,420,1500,120\nFebruary,395,1500,90\nMarch,410,1500,150\n",
    "Work/Project plan.md": """# Project plan

| Week | What | Who |
|---|---|---|
| 1 | Interviews | Alice, Dan |
| 2 | Sketches | Alice |
| 3 | Review | everyone |
""",
}

NOTES = {
    "Documents/Notes/Ideas for the garden.md": "# Ideas for the garden\n\n- Tomatoes by the fence\n- A bench under the tree\n- Ask Frank about the old ladder\n\n#home\n",
    "Documents/Notes/Books to read.md": "# Books to read\n\n- [ ] The one Carol lent me\n- [x] The lighthouse novel\n- [ ] Something about bread\n\n#reading\n",
    "Documents/Notes/Meeting notes.md": "# Meeting notes\n\n**Team planning**\n\n- Interviews this week\n- Dan books the room\n- Next review on Thursday\n\n#work\n",
}


def main():
    ap = argparse.ArgumentParser(description="Made-up demo data for an OwnWing install")
    ap.add_argument("--users", required=True, help="OWNWING_USERS")
    ap.add_argument("--data", default="", help="OWNWING_DATA (passed to the apps' own loaders)")
    ap.add_argument("--user", required=True, help="whose folder gets it (an account in OwnWing ID)")
    ap.add_argument("--apps", default="core,photos", help="COMPOSE_PROFILES: only the apps the install runs")
    ap.add_argument("--all", action="store_true", help="every app's data, running or not")
    ap.add_argument("--force", action="store_true", help="even when the folders already hold real files")
    ap.add_argument("--root", default=os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", "..")))
    ap.add_argument("--url", action="append", default=[], help="app=https://… (an app's address, for its loader)")
    ap.add_argument("--uid", type=int)
    ap.add_argument("--gid", type=int)
    a = ap.parse_args()

    if not a.user.replace("-", "").replace("_", "").replace(".", "").isalnum():
        sys.exit(f"ownwing demo: {a.user} isn't a username")
    users = os.path.abspath(a.users)
    if not os.path.isdir(users):
        sys.exit(f"ownwing demo: {users} doesn't exist (OWNWING_USERS; is its drive mounted?)")
    home = os.path.join(users, a.user)
    mark = os.path.join(home, MARK)
    ours = set()
    if os.path.isfile(mark):
        ours = {l.strip() for l in open(mark, encoding="utf-8") if l.strip()}

    # the guard: any file in anyone's folder that the demo didn't write is someone's real data
    real = []
    for person in sorted(os.listdir(users)):
        top = os.path.join(users, person)
        if person.startswith(".") or not os.path.isdir(top):
            continue  # .ownwing holds the apps' own state, never a person's files
        for d, dirs, files in os.walk(top):
            dirs[:] = [x for x in dirs if not x.startswith(".")]
            for f in files:
                rel = os.path.relpath(os.path.join(d, f), home if person == a.user else users)
                if f.startswith(".") or (person == a.user and rel in ours):
                    continue
                real.append(os.path.relpath(os.path.join(d, f), users))
    if real and not a.force:
        print(f"ownwing demo: this install already holds {len(real)} file(s) it didn't write, e.g. {real[0]}.\n"
              "  Demo data is for a new or scratch install. Load it anyway (it only adds files): ./ownwing demo --force",
              file=sys.stderr)
        sys.exit(1)

    profiles = set(p.strip() for p in a.apps.split(","))
    want = [p for p, prof in PARTS.items() if a.all or prof is None or prof in profiles]
    urls = dict(u.split("=", 1) for u in a.url if "=" in u)
    written = set(ours)
    made_dirs = []

    def put(rel, data=None, copy=None):
        path = os.path.join(home, rel)
        d = os.path.dirname(path)
        if not os.path.isdir(d):
            top = d
            while not os.path.isdir(os.path.dirname(top)):
                top = os.path.dirname(top)
            os.makedirs(d)
            made_dirs.append(top)
        if copy:
            shutil.copyfile(copy, path)
        else:
            with open(path, "w", encoding="utf-8", newline="") as f:
                f.write(data)
        written.add(rel)
        if a.uid is not None:
            os.chown(path, a.uid, a.gid if a.gid is not None else -1)

    # an app lists a folder as a calendar, a list or an address book only with a .collection.json in it
    # (and its folder name must be a plain slug: "To do" is the folder to-do)
    slug = lambda name: name.lower().replace(" ", "-")
    colors = ["#0a84ff", "#ff9f0a", "#34c759", "#bf5af2", "#ff375f"]

    def collections(top, names, kind):
        for i, name in enumerate(sorted(names)):
            meta = {"name": "Contacts" if top == "Contacts" else name, "color": colors[i % len(colors)]}
            if kind:
                meta["kind"] = kind
                meta["source"] = "local"
                if kind == "reminders":
                    meta["icon"] = "list"
            put(f"{top}/{slug(name)}/.collection.json", json.dumps(meta, indent=2) + "\n")

    if not os.path.isdir(home):
        os.makedirs(home)
        made_dirs.append(home)
    today = dt.date.today()
    done, hooked = [], []
    for part in want:
        hook = os.path.join(a.root, "apps", HOOK_APP[part], "demo", "load")
        if os.access(hook, os.X_OK):
            if HOOK_APP[part] in hooked:
                continue
            cmd = [hook, "--users", users, "--user", a.user, "--data", a.data, "--url", urls.get(HOOK_APP[part], "")]
            if subprocess.run(cmd).returncode != 0:
                sys.exit(f"ownwing demo: {hook} failed")
            hooked.append(HOOK_APP[part])
            done.append(f"{part} (its own loader)")
            continue
        if part == "photos":
            src = os.path.join(a.root, "docs", "site", "public", "photos")
            pics = sorted(f for f in os.listdir(src) if f.endswith(".webp")) if os.path.isdir(src) else []
            for f in pics:
                put(f"Photos/Demo/{f}", copy=os.path.join(src, f))
            if pics:
                put("Photos/Demo/CREDITS.txt", "Public-domain (CC0) photographs from StockSnap; each one's author and source:\n"
                    "docs/site/public/shots/credits.txt in OwnWing's repository.\n")
            done.append(f"photos ({len(pics)})")
        elif part == "files":
            for rel, text in FILES.items():
                put(rel, text)
            done.append(f"files ({len(FILES)})")
        elif part == "calendar":
            rows = events(today)
            for cal, name, text in rows:
                put(f"Calendar/{slug(cal)}/{name}", text)
            collections("Calendar", {c for c, _, _ in rows}, "events")
            done.append(f"calendar ({len(rows)} events)")
        elif part == "reminders":
            rows = reminders(today)
            for lst, name, text in rows:
                put(f"Calendar/{slug(lst)}/{name}", text)
            collections("Calendar", {c for c, _, _ in rows}, "reminders")
            done.append(f"reminders ({len(rows)})")
        elif part == "contacts":
            rows = contacts()
            for book, name, text in rows:
                put(f"Contacts/{book}/{name}", text)
            collections("Contacts", {b for b, _, _ in rows}, None)
            done.append(f"contacts ({len(rows)})")
        elif part == "notes":
            for rel, text in NOTES.items():
                put(rel, text)
            done.append(f"notes ({len(NOTES)}, as Markdown in Documents/Notes: import them in Notes)")

    with open(mark, "w", encoding="utf-8") as f:
        f.write("".join(sorted(r + "\n" for r in written)))
    if a.uid is not None:  # run as root: the folders and files it made belong to the apps' user
        g = a.gid if a.gid is not None else -1
        os.chown(mark, a.uid, g)
        for top in made_dirs:
            for d, _, _ in os.walk(top):
                os.chown(d, a.uid, g)
    print(f"demo data for {a.user}: " + ", ".join(done))
    skipped = [p for p in PARTS if p not in want]
    if skipped:
        print(f"  not loaded (the install doesn't run them; --all writes them anyway): {', '.join(skipped)}")
    print("  Photos and Files pick them up at their next scan; they're ordinary files in "
          f"{home}, so deleting them removes the demo.")


if __name__ == "__main__":
    main()
