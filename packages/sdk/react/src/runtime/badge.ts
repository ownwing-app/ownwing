// A toolbar item's badge (README § 4.4, revision 3): a number above 0 ("99+" from 100), `true` a dot, or text of at most
// 3 characters. null: none; "": the dot.
import type { Json } from "@ownwing/sdk/ui";

export function badgeText(v: Json | undefined): string | null {
  if (v === null || v === undefined || v === false) return null;
  if (v === true) return "";
  if (typeof v === "number") return Number.isFinite(v) && v > 0 ? (v >= 100 ? "99+" : String(Math.ceil(v))) : null;
  if (typeof v === "string") {
    const s = [...v].slice(0, 3).join("");
    return s === "" ? null : s;
  }
  return null;
}
