import { describe, expect, it } from "vitest";
import { dayAxis, labelled } from "../src/ui/chart.tsx";

describe("a chart over days", () => {
  it("has every day from the first to the last, whatever order or gaps the points have", () => {
    expect(dayAxis(["2026-12-22", "2026-12-20", "2026-12-20"])).toEqual(["2026-12-20", "2026-12-21", "2026-12-22"]);
    expect(dayAxis(["2027-03-27", "2027-03-29"])).toEqual(["2027-03-27", "2027-03-28", "2027-03-29"]); // clocks change
    expect(dayAxis(["2026-12-20"])).toEqual(["2026-12-20"]);
  });
  it("is only for whole days", () => {
    expect(dayAxis([])).toBeNull();
    expect(dayAxis(["2026-12-20T10:00:00Z", "2026-12-21"])).toBeNull();
    expect(dayAxis(["2020-01-01", "2026-12-21"])).toBeNull();
  });
  it("labels a few, never the same one twice, and always the last", () => {
    expect(labelled(7, 5)).toEqual([0, 2, 4, 6]);
    expect(labelled(30, 5)).toEqual([5, 11, 17, 23, 29]);
    expect(labelled(2, 5)).toEqual([0, 1]);
    expect(labelled(1, 5)).toEqual([0]);
  });
});
