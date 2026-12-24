#!/usr/bin/env python3
"""Stand-ins for what the Android app needs from OwnWing and an adaptive extension, for the emulator
(tools/scripts/agent/android-emu.sh, tools/agent/trees/android.md § See it). Dev only: no secrets, every answer is a
fixture from packages/contracts/.

  fake-servers.py id  [port]   OwnWing: /api/account, /api/apps, /api/prefs, /api/admin/*, Home's /api/search and /api/hub,
                               ... (packages/contracts/auth/*.json)
  fake-servers.py ext [port]   an adaptive extension: /api/auth/phone, /api/ui/<example> (packages/contracts/ui/examples/*.json)
                               and the data those screens read (clients/android/app/src/test/resources/adaptive/*.json, or made up
                               here for revision 3's accessory, inputs and actions)

The modules (Files, Photos, Notes, Calendar, Reminders, Contacts) are the real dev servers; `/api/apps`
lists them at the addresses in the file named by $FAKE_APPS (JSON: {"files": "http://10.0.2.2:8099", ...}).
"""
import json, os, sys, time
from datetime import datetime, timedelta, timezone
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
AUTH = os.path.join(ROOT, "packages", "contracts", "auth")
UI = os.path.join(ROOT, "packages", "contracts", "ui", "examples")
RES = os.path.join(ROOT, "clients", "android", "app", "src", "test", "resources", "adaptive")


def load(path):
    with open(path) as f:
        return json.load(f)


def auth(name):
    return load(os.path.join(AUTH, name + ".json"))


def apps():
    base = auth("apps")
    mine = json.load(open(os.environ["FAKE_APPS"])) if os.environ.get("FAKE_APPS") else {}
    out = []
    for m, color in [("files", "#36A9FF"), ("photos", "#FF7FA8"), ("notes", "#9A7BFF"), ("calendar", "#FF6152"), ("reminders", "#2DBE8D"), ("contacts", "#17B8C4")]:
        if m in mine:
            out.append({"id": m, "name": m.capitalize(), "url": mine[m], "icon": "", "color": color, "core": True})
    out += [a for a in base["data"]["apps"] if "ui" in a or a["id"] not in mine]
    for a in out:
        if a["id"] == "sample-notes" and "ext" in mine:
            a["url"] = mine["ext"]
    return {"ok": True, "data": {"apps": [a for a in out if a["id"] not in ("photos",) or "photos" in mine]}}


def account():
    a = auth("account")
    a["data"]["apps"] = apps()["data"]["apps"]
    return a


def id_routes(path, q):
    if path == "/.well-known/openid-configuration":
        return auth("openid-configuration")
    r = {
        "/api/account": account, "/api/apps": apps,
        "/api/prefs": lambda: {"ok": True, "data": {"theme": os.environ.get("FAKE_THEME", "system")}},
        "/api/account/activity": lambda: auth("activity"),
        "/api/account/agents": lambda: auth("agents")["list"],
        "/api/account/app-passwords": lambda: auth("app-passwords")["list"],
        "/api/account/storage": lambda: auth("storage"),
        "/api/account/totp": lambda: auth("totp")["status"],
        "/api/admin/people": lambda: auth("people"),
        "/api/admin/roles": lambda: auth("catalog"),
        "/api/admin/groups": lambda: auth("groups"),
        "/api/admin/apps": lambda: auth("applications"),
        "/api/admin/storage": lambda: auth("storage"),
        "/api/admin/audit": lambda: {"ok": True, "data": {"events": auth("activity")["data"]["events"]}},
        # Home: the search across the apps and Today, as OwnWing answers them (the fixtures whatever the query)
        "/api/search": lambda: auth("search"),
        "/api/hub": lambda: auth("hub"),
    }.get(path)
    return r() if r else None


# revision 3's examples read these (accessory, inputs, actions): made up, like the fixtures
CLIENTS = [{"id": "c1", "name": "Sample Client Ltd", "city": "Lyon"}, {"id": "c2", "name": "Northwind Example", "city": "Brussels"},
           {"id": "c3", "name": "alpha Example", "city": "Geneva"}, {"id": "c4", "name": "Atelier Example", "city": "Nantes"},
           {"id": "c5", "name": "Example Bakery", "city": "Lille"}, {"id": "c6", "name": "Harbour Example", "city": "Porto"}]
INVOICES = [
    {"id": "i1", "number": "INV-0042", "client": "Sample Client Ltd", "date": "2026-12-01", "amount": 1305, "status": "Sent"},
    {"id": "i2", "number": "INV-0041", "client": "Northwind Example", "date": "2026-11-28", "amount": 585, "status": "Paid"},
    {"id": "i3", "number": "INV-0040", "client": "alpha Example", "date": "2026-11-02", "amount": 90, "status": "Overdue"},
    {"id": "i4", "number": "INV-0043", "client": "Atelier Example", "date": "2026-12-03", "amount": 2400, "status": "Draft"},
    {"id": "i5", "number": "INV-0039", "client": "Example Bakery", "date": "2026-10-15", "amount": 310.5, "status": "Archived"},
    {"id": "i6", "number": "INV-0038", "client": "Harbour Example", "date": "2026-10-30", "amount": 760, "status": "Overdue"},
]
EXPORT = "number,client,date,amount,status\n" + "".join(
    f"{i['number']},{i['client']},{i['date']},{i['amount']},{i['status']}\n" for i in INVOICES)


def timer_current():
    started = datetime.now(timezone.utc) - timedelta(hours=1, minutes=5, seconds=9)
    return {"running": True, "id": "e41", "project": "Website redesign", "startedAt": started.strftime("%Y-%m-%dT%H:%M:%SZ"), "counted": 0}


def clients(q):
    text = (parse_qs(q).get("q") or [""])[0].strip().lower()
    return {"items": [c for c in CLIENTS if text in c["name"].lower() or text in c["city"].lower()]}


def ext_routes(path, q):
    home = "tasks"
    if os.environ.get("FAKE_UI") and os.path.exists(os.environ["FAKE_UI"]):
        home = open(os.environ["FAKE_UI"]).read().strip() or home  # the example /api/ui/home answers with
    name = {"/api/ui/home": home, "/api/ui/tasks": "tasks", "/api/ui/task": "task", "/api/ui/tasks/new": "task-new",
            "/api/ui/settings": "settings", "/api/ui/overview": "overview", "/api/ui/planner/month": "planner-month",
            "/api/ui/planner/week": "planner-week", "/api/ui/fitness/today": "fitness-today", "/api/ui/fitness/plan": "fitness-plan",
            "/api/ui/fitness/progress": "fitness-progress", "/api/ui/timer": "timer", "/api/ui/document": "document",
            "/api/ui/table": "table", "/api/ui/richtext": "richtext", "/api/ui/gradients": "gradients",
            "/api/ui/accessory": "accessory", "/api/ui/inputs": "inputs", "/api/ui/charts": "charts", "/api/ui/actions": "actions",
            "/api/ui/scanner": "scanner"}.get(path)
    if name:
        return load(os.path.join(UI, name + ".json"))
    made = {"/api/timer/current": timer_current, "/api/clients": lambda: clients(q), "/api/invoices": lambda: {"items": INVOICES},
            "/api/inbox/summary": lambda: {"unread": 3}}.get(path)
    if made:
        return made()
    data = {"/api/tasks": "tasks", "/api/lists": "lists", "/api/prefs": "prefs", "/api/me": "me", "/api/stats": "stats",
            "/api/expenses": "expenses", "/api/events": "events", "/api/time/current": "current"}.get(path)
    if path.startswith("/api/tasks/"):
        data = "task"
    return load(os.path.join(RES, data + ".json")) if data else None


# a 1x1 grey PNG
THUMB = bytes.fromhex("89504e470d0a1a0a0000000d4948445200000001000000010800000000"
                      "3a7e9b550000000a49444154789c63d8010000ba00b99e9ee2050000000049454e44ae426082")


class H(BaseHTTPRequestHandler):
    mode = "id"

    def send(self, code, body, ctype="application/json", headers=()):
        raw = body if isinstance(body, bytes) else json.dumps(body).encode()
        self.send_response(code)
        self.send_header("content-type", ctype)
        for k, v in headers:
            self.send_header(k, v)
        self.send_header("content-length", str(len(raw)))
        self.end_headers()
        self.wfile.write(raw)

    def body(self):
        n = int(self.headers.get("content-length") or 0)
        return self.rfile.read(n) if n else b""

    def do_GET(self):
        u = urlparse(self.path)
        # the document example's invoice: the made-up PDF next to the examples
        if self.mode == "ext" and u.path.endswith("/pdf"):
            with open(os.path.join(UI, "fixtures", "invoice.pdf"), "rb") as f:
                return self.send(200, f.read(), "application/pdf")
        # the actions example's download: a small CSV, named by the answer
        # Home's thumbnails: a small grey PNG for any (the fixtures name no real picture)
        if self.mode == "id" and u.path == "/api/hub/thumb":
            return self.send(200, THUMB, "image/png")
        if self.mode == "ext" and u.path == "/api/invoices/export.csv":
            return self.send(200, EXPORT.encode(), "text/csv; charset=utf-8", [("content-disposition", 'attachment; filename="invoices.csv"')])
        try:
            out = id_routes(u.path, u.query) if self.mode == "id" else ext_routes(u.path, u.query)
        except FileNotFoundError:
            out = None
        if u.path == "/api/ui/events":
            self.send_response(200); self.send_header("content-type", "text/event-stream"); self.end_headers()
            try:
                while True:
                    time.sleep(15); self.wfile.write(b": ping\n\n"); self.wfile.flush()
            except Exception:
                return
        if out is None:
            return self.send(404, {"ok": False, "error": "not in the fake"})
        self.send(200, out)

    def do_POST(self):
        u = urlparse(self.path)
        self.body()
        if self.mode == "id" and u.path == "/oauth/token":
            return self.send(200, {"access_token": "dev", "token_type": "Bearer", "expires_in": 3600, "refresh_token": "hrt_dev"})
        if self.mode == "ext" and u.path == "/api/auth/phone":
            return self.send(200, {"session": "dev-session"})
        if self.mode == "ext" and u.path == "/api/invoices/import":
            return self.send(200, {"imported": ["INV-0044"]})
        self.send(200, {"ok": True, "data": {}})

    do_PUT = do_PATCH = do_DELETE = do_POST

    def log_message(self, *a):
        pass


if __name__ == "__main__":
    mode = sys.argv[1] if len(sys.argv) > 1 else "id"
    port = int(sys.argv[2]) if len(sys.argv) > 2 else (8110 if mode == "id" else 8111)
    H.mode = mode
    ThreadingHTTPServer(("0.0.0.0", port), H).serve_forever()
