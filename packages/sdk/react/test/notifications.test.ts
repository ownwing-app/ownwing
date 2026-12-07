// The frame's Notifications place: the feed (pages, polling, read, clear), sections by day, the badge, the alerts.
import { describe, expect, it } from "vitest";
import { ASKED_KEY, Feed, answerAsk, readAnswer, sectionsByDay, shouldAsk, showAlerts, unreadBadge, type NotificationItem } from "../src/runtime/notifications.ts";

const item = (id: string, time: number, read = false): NotificationItem => ({ id, app: "pomodoro", kind: "round.done", title: `T ${id}`, time, read });

describe("the answer and the badge", () => {
  it("drops malformed rows and counts", () => {
    const a = readAnswer({ items: [item("a", 1), { id: "b" }, null], unread: 3, next: 9 });
    expect(a).toEqual({ items: [item("a", 1)], unread: 3, next: 9 });
    expect(readAnswer(null)).toEqual({ items: [], unread: 0, next: null });
  });
  it("shows nothing at 0 and 99+ above 99", () => {
    expect([0, 1, 99, 100].map(unreadBadge)).toEqual(["", "1", "99", "99+"]);
  });
});

describe("sections by day", () => {
  const words = { today: "Today", yesterday: "Yesterday", date: (t: number, y: boolean) => `${new Date(t).toISOString().slice(0, 10)}${y ? "+y" : ""}` };
  it("Today, Yesterday, then the date, the year only when it isn't this year; newest first", () => {
    const now = new Date(2026, 11, 6, 15, 0).getTime();
    const s = sectionsByDay([item("y", new Date(2026, 11, 5, 9).getTime()), item("t1", new Date(2026, 11, 6, 8).getTime()), item("old", new Date(2025, 11, 30, 9).getTime()), item("t2", new Date(2026, 11, 6, 14).getTime()), item("w", new Date(2026, 11, 1, 9).getTime())], now, words);
    expect(s.map((x) => x.title)).toEqual(["Today", "Yesterday", expect.not.stringContaining("+y"), expect.stringContaining("+y")]);
    expect(s[0]!.items.map((i) => i.id)).toEqual(["t2", "t1"]);
  });
});

/** A relay that answers by query, recording each request. */
function relay(pages: Record<string, unknown>) {
  const calls: string[] = [];
  const get = async (p: string) => {
    calls.push(`GET ${p}`);
    const k = Object.keys(pages).find((q) => p.includes(q));
    return k ? pages[k] : { items: [], unread: 0, next: null };
  };
  const post = async (p: string, b: Record<string, unknown>) => {
    calls.push(`POST ${p} ${JSON.stringify(b)}`);
    return { unread: 0 };
  };
  return { calls, get, post };
}

describe("the feed", () => {
  it("loads 50, then the next page from `next`", async () => {
    const r = relay({ "before=5": { items: [item("old", 4, true)], unread: 1, next: null }, "limit=50": { items: [item("a", 9), item("b", 5)], unread: 1, next: 5 } });
    const f = new Feed(r.get, r.post);
    await f.load();
    expect(f.state).toMatchObject({ loaded: true, unread: 1, next: 5 });
    await f.more();
    expect(f.state.items.map((i) => i.id)).toEqual(["a", "b", "old"]);
    expect(f.state.next).toBeNull();
    expect(r.calls).toEqual(["GET /api/notifications?limit=50", "GET /api/notifications?limit=50&before=5"]);
  });

  it("polls since the newest it saw, and alerts the new unread ones only", async () => {
    const fresh: string[][] = [];
    const r = relay({ "limit=1": { items: [item("a", 100)], unread: 1, next: null }, "since=100": { items: [item("b", 200), item("c", 150, true)], unread: 2, next: null } });
    const f = new Feed(r.get, r.post, (n) => fresh.push(n.map((i) => i.id)));
    await f.poll(); // the first look learns where it is: nothing to alert
    expect(f.state.unread).toBe(1);
    expect(fresh).toEqual([]);
    await f.poll();
    expect(r.calls.at(-1)).toBe("GET /api/notifications?since=100&limit=50");
    expect(fresh).toEqual([["b"]]);
    expect(f.state.unread).toBe(2);
  });

  it("marks read and clears, one or all, the relay's count winning", async () => {
    const r = relay({ "limit=50": { items: [item("a", 2), item("b", 1)], unread: 2, next: null } });
    const f = new Feed(r.get, r.post);
    await f.load();
    await f.markRead(["a"]);
    expect(f.state.items.find((i) => i.id === "a")!.read).toBe(true);
    await f.markRead();
    expect(f.state.items.every((i) => i.read)).toBe(true);
    await f.clear(["a"]);
    expect(f.state.items.map((i) => i.id)).toEqual(["b"]);
    await f.clear();
    expect(f.state.items).toEqual([]);
    expect(r.calls.slice(1)).toEqual(['POST /api/notifications/read {"ids":["a"]}', "POST /api/notifications/read {}", 'POST /api/notifications/clear {"ids":["a"]}', "POST /api/notifications/clear {}"]);
  });
});

describe("the alerts", () => {
  const mem = () => {
    const m = new Map<string, string>();
    return { getItem: (k: string) => m.get(k) ?? null, setItem: (k: string, v: string) => void m.set(k, v), m };
  };
  it("asks politely once, only while the browser hasn't answered", async () => {
    let asked = 0;
    class N {
      static permission = "default";
      static requestPermission = async () => (asked++, "granted");
    }
    const storage = mem();
    expect(shouldAsk({ N: N as never, storage })).toBe(true);
    expect(await answerAsk(true, { N: N as never, storage })).toBe(true);
    expect(asked).toBe(1);
    expect(storage.m.get(ASKED_KEY)).toBe("on");
    expect(shouldAsk({ N: N as never, storage })).toBe(false);
    const other = mem();
    await answerAsk(false, { N: N as never, storage: other });
    expect(asked).toBe(1);
    expect(shouldAsk({ N: N as never, storage: other })).toBe(false);
    N.permission = "denied";
    expect(shouldAsk({ N: N as never, storage: mem() })).toBe(false);
  });

  it("shows each new one with the app's name and its id as the tag, only when allowed", () => {
    const shown: { title: string; o: NotificationOptions }[] = [];
    class N {
      static permission = "granted";
      onclick: (() => void) | null = null;
      constructor(title: string, o: NotificationOptions) {
        shown.push({ title, o });
      }
      close() {}
    }
    expect(showAlerts([{ ...item("a", 1), body: "Time for a break." }], "Pomodoro", () => {}, { N: N as never })).toBe(1);
    expect(shown).toEqual([{ title: "Pomodoro: T a", o: { body: "Time for a break.", tag: "a" } }]);
    N.permission = "default";
    expect(showAlerts([item("b", 1)], "Pomodoro", () => {}, { N: N as never })).toBe(0);
  });
});
