// The on-device preview against the server's renderer: packages/contracts/photos/edit-golden.json is made by
// apps/photos/server/src/edit.rs (test edit::tests::golden_vectors). Everything must match within 1.
import { describe, expect, it } from "vitest";
import raw from "../../../../../packages/contracts/photos/edit-golden.json?raw";
import { autoLevels, compose, geometry, inscribed, invert, lumaHistogram, shadeOf, shadePixel, vignetteFrame, view, type Adjust, type Levels } from "./editMath";

type Case = { name: string; edit: Partial<Adjust>; auto_image: number | null; adjusting: boolean; levels: Levels; lut: number[]; out: number[][][] };
const golden = JSON.parse(raw) as {
  size: [number, number];
  positions: [number, number][];
  colors: [number, number, number][];
  auto_images: { name: string; pixels: number[] }[];
  cases: Case[];
};

const within1 = (got: ArrayLike<number>, want: ArrayLike<number>, what: string) => {
  expect(got.length, what).toBe(want.length);
  for (let i = 0; i < want.length; i++) if (Math.abs(got[i] - want[i]) > 1) throw new Error(`${what}[${i}]: got ${got[i]}, want ${want[i]}`);
};

describe("edit math matches the server's renderer", () => {
  it("has the cases", () => expect(golden.cases.length).toBeGreaterThan(40));

  for (const c of golden.cases) {
    it(c.name, () => {
      const lv: Levels = c.auto_image === null ? [0, 1, 1] : autoLevels(lumaHistogram(golden.auto_images[c.auto_image].pixels, 3));
      lv.forEach((v, i) => expect(v, `levels[${i}]`).toBeCloseTo(c.levels[i], 9));
      const s = shadeOf(c.edit, lv);
      expect(s.adjusting).toBe(c.adjusting);
      within1(s.lut, c.lut, "lut");
      const frame = vignetteFrame(...golden.size);
      golden.positions.forEach(([x, y], p) => {
        golden.colors.forEach(([r, g, b], k) => {
          const out = [0, 0, 0];
          shadePixel(s, r, g, b, x, y, frame, out);
          within1(out, c.out[p][k], `${c.name} at ${x},${y} colour ${k}`);
        });
      });
    });
  }
});

describe("geometry", () => {
  const apply = (m: number[], x: number, y: number) => [m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]];
  it("quarter turns clockwise and the flip move the corners like vips", () => {
    // 400 × 300: one turn clockwise puts the top-left corner at the top right of a 300 × 400 image
    const g = geometry(400, 300, { turns: 1, flip: false, straighten: 0 });
    expect([g.w, g.h]).toEqual([300, 400]);
    expect(apply(g.m, 0, 0)).toEqual([300, 0]);
    const f = geometry(400, 300, { turns: 0, flip: true, straighten: 0 });
    expect(apply(f.m, 0, 0)).toEqual([400, 0]);
    expect(apply(invert(compose(f.m, [1, 0, 0, 1, 0, 0])), 400, 0)).toEqual([0, 0]);
  });
  it("straighten keeps the centre and stays inside the photo (to the pixel)", () => {
    const g = geometry(400, 300, { turns: 0, flip: false, straighten: 10 });
    const back = invert(g.m);
    const c = apply(back, g.w / 2, g.h / 2);
    expect(Math.abs(c[0] - 200)).toBeLessThan(1);
    expect(Math.abs(c[1] - 150)).toBeLessThan(1);
    for (const [x, y] of [[0, 0], [g.w, 0], [0, g.h], [g.w, g.h]]) {
      const [bx, by] = apply(back, x, y);
      expect(bx).toBeGreaterThanOrEqual(-1);
      expect(by).toBeGreaterThanOrEqual(-1);
      expect(bx).toBeLessThanOrEqual(401);
      expect(by).toBeLessThanOrEqual(301);
    }
  });
  it("straighten lands where vips puts the pixels", () => {
    // marker centroids measured with `vips rotate` (6.5°) on a 400 × 300 image: input index → output
    // index in vips's 431 × 343 result, before the server cuts the inscribed rectangle out of it
    const seen = [[52, 52, 79.79, 57.56], [342, 62, 366.78, 100.32], [200, 150, 215.74, 171.68], [302, 202, 311.19, 234.89], [102, 242, 107.96, 251.99]];
    const g = geometry(400, 300, { turns: 0, flip: false, straighten: 6.5 });
    const [iw, ih] = inscribed(400, 300, 6.5);
    const [ox, oy] = [Math.trunc((431 - iw) / 2), Math.trunc((343 - ih) / 2)];
    expect([g.w, g.h]).toEqual([Math.trunc(iw), Math.trunc(ih)]);
    for (const [x, y, vx, vy] of seen) {
      const [qx, qy] = apply(g.m, x + 0.5, y + 0.5);
      expect(Math.abs(qx - 0.5 + ox - vx)).toBeLessThan(0.1);
      expect(Math.abs(qy - 0.5 + oy - vy)).toBeLessThan(0.1);
    }
  });
  it("the vignette is measured from the crop", () => {
    const g = geometry(400, 300, { turns: 0, flip: false, straighten: 0 });
    // showing the whole photo, vignette of the right half: its centre is at 3/4 of the width
    const v = view(g, [0, 0, 1, 1], [0.5, 0, 0.5, 1], 400);
    expect(v.vig.cx).toBeCloseTo(300, 6);
    expect(v.vig.cy).toBeCloseTo(150, 6);
    // showing the crop itself: the server's own frame
    const own = view(g, [0.5, 0, 0.5, 1], [0.5, 0, 0.5, 1], 300);
    const f = vignetteFrame(200, 300);
    expect(own.vig.cx).toBeCloseTo(f.cx, 6);
    expect(own.vig.kx).toBeCloseTo(f.kx, 9);
  });
});
