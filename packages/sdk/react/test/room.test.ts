// The room's colours: the same as the brand's own function (docs/brand/system/tokens.mjs), for the core apps and any extension.
import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
// @ts-expect-error plain JavaScript, no types
import { app, APPS, contrast as brandContrast } from "../../../../docs/brand/system/tokens.mjs";
import { PIECES, STEEL, chartColors, contrast, pieceVars, roomOf, roomVars } from "../src/runtime/room.ts";

const CORE = ["photos", "files", "notes", "calendar", "reminders", "contacts"].map((id) => (APPS as Record<string, [string, string]>)[id]![0]);
const COLORS = [...CORE, "#2A8240", "#5B5BD6", "#B7791F", "#EE5596", ...Object.values(PIECES)];

describe("the room an extension's colour paints", () => {
  it.each(COLORS)("%s is worked out as the brand does", (hex) => {
    expect(roomOf(hex)).toEqual(app(hex));
    expect(contrast(hex, "#14183D")).toBe(brandContrast(hex, "#14183D"));
  });

  it("a colour too dark for ink is lightened until ink reads on it", () => {
    for (const hex of ["#2A8240", "#5B5BD6", "#000000"]) expect(contrast(roomOf(hex).paint[0], "#14183D")).toBeGreaterThanOrEqual(4.5);
  });

  it("no colour, or one that isn't, is the grey-blue", () => {
    expect(roomOf("").piece).toBe(STEEL);
    expect(roomOf("tomato").piece).toBe(STEEL);
    expect(roomOf("#ee5596ff")).toEqual(roomOf("#EE5596"));
  });

  it("writes the variables the core apps' tokens.css has", () => {
    const css = readFileSync("../../../apps/files/web/src/styles/tokens.css", "utf8");
    for (const [k, v] of Object.entries(roomVars("#36A9FF"))) expect(css).toContain(`${k}: ${v};`);
  });

  it("gives each named colour a solid, a text and a soft", () => {
    const v = pieceVars();
    expect(Object.keys(v)).toHaveLength(13 * 3);
    expect(v["--c-red"]).toBe(`light-dark(${roomOf(PIECES.red).paint.join(", ")})`);
  });

  it("a chart's own colours: the accent first, never the same piece twice", () => {
    expect(chartColors("#3B6CFF")).toEqual(["accent", "cyan", "yellow", "green", "pink", "teal", "orange", "purple", "brown", "mint", "gray"]);
    expect(chartColors("#ff9a3d")).toEqual(["accent", "cyan", "yellow", "green", "pink", "teal", "purple", "brown", "mint", "gray"]);
    expect(chartColors("#36A9FF")).not.toContain("cyan");
  });
});
