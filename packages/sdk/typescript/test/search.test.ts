import { describe, expect, it } from "vitest";
import { rank, searchAnswer, searchQuery } from "../src/search.js";

describe("searchQuery", () => {
  it("trims q, defaults and clamps limit", () => {
    expect(searchQuery("/api/search?q=%20cafe%20&limit=5")).toEqual({ q: "cafe", limit: 5 });
    expect(searchQuery(new URLSearchParams("q=a"))).toEqual({ q: "a", limit: 20 });
    expect(searchQuery(new URL("http://x/api/search?q=a&limit=999")).limit).toBe(50);
    expect(searchQuery("/s?q=a&limit=0").limit).toBe(1);
    expect(searchQuery("/s?q=a&limit=-4").limit).toBe(1);
    expect(searchQuery("/s?q=a&limit=abc").limit).toBe(20);
    expect(searchQuery("/s")).toEqual({ q: "", limit: 20 });
  });
  it("cuts q to 200 characters", () => {
    expect(searchQuery(`/s?q=${"é".repeat(300)}`).q).toBe("é".repeat(200));
  });
});

describe("searchAnswer", () => {
  const ok = { id: "1", title: "A", kind: "note", url: "/n/1" };
  it("drops malformed hits and cuts to the limit", () => {
    const a = searchAnswer("notes", [ok, { ...ok, id: "" }, { ...ok, url: "https://evil" }, { ...ok, url: "//evil" }, null, { ...ok, id: "2" }, { ...ok, id: "3" }], 2);
    expect(a).toEqual({ app: "notes", items: [ok, { ...ok, id: "2" }] });
  });
  it("keeps good optional fields, drops bad ones", () => {
    const a = searchAnswer("x", [{ ...ok, subtitle: "s", date: 12.7, thumb: "/t/1" }, { ...ok, id: "2", subtitle: 3, date: "no", thumb: "http://x" }]);
    expect(a.items[0]).toEqual({ ...ok, subtitle: "s", date: 12, thumb: "/t/1" });
    expect(a.items[1]).toEqual({ ...ok, id: "2" });
  });
});

describe("rank", () => {
  const items = [
    { t: "Tax return", n: "documents" },
    { t: "Notes on cafe", n: "" },
    { t: "Café Paris", n: "" },
    { t: "Unrelated", n: "a café inside" },
    { t: "Scafell", n: "" },
    { t: "Cafeteria menu", n: "" },
  ];
  it("title start, word start, contains, other fields; accents and case ignored; stable", () => {
    expect(rank(items, "CAFE", ["t", "n"]).map((i) => i.t)).toEqual(["Café Paris", "Cafeteria menu", "Notes on cafe", "Scafell", "Unrelated"]);
  });
  it("accepts functions, and an empty query matches nothing", () => {
    expect(rank(items, "tax", [(i) => i.t])).toEqual([items[0]]);
    expect(rank(items, "  ", ["t"])).toEqual([]);
  });
});
