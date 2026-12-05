// Pure rules of the revision 3 inputs (packages/contracts/ui/README.md § 4.12.1–4.12.2): tokens, suggestions, options from a source.
import type { Json } from "@ownwing/sdk/ui";
import { isMap } from "./values.ts";

export type TokenKind = "text" | "email" | "url";

/** HTML's `type=email` rule (the WHATWG "valid e-mail address" grammar). */
const EMAIL = /^[a-zA-Z0-9.!#$%&'*+/=?^_`{|}~-]+@[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?(?:\.[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?)*$/;

/** Does `token` fit its kind? `text` always does; `url` is http(s):// and a host. */
export function validToken(token: string, kind: TokenKind): boolean {
  if (kind === "email") return EMAIL.test(token);
  if (kind === "url") {
    if (!/^https?:\/\/[^\s/?#]+/i.test(token) || /\s/.test(token)) return false;
    try {
      return new URL(token).hostname !== "";
    } catch {
      return false;
    }
  }
  return true;
}

export const MAX_TOKENS = 100;
export const maxItems = (v: unknown): number => (typeof v === "number" && Number.isFinite(v) ? Math.min(MAX_TOKENS, Math.max(1, Math.floor(v))) : MAX_TOKENS);

/** Adds the typed text to the tokens: trimmed; empty, duplicate and beyond-the-limit ones are dropped. Same array when nothing changes. */
export function commitToken(tokens: string[], text: string, max = MAX_TOKENS): string[] {
  const t = text.trim();
  if (!t || tokens.includes(t) || tokens.length >= max) return tokens;
  return [...tokens, t];
}

/** The keys that commit the text: Enter and comma, and a space for email tokens. */
export const commitsOn = (key: string, kind: TokenKind): boolean => key === "Enter" || key === "," || (key === " " && kind === "email");

/** Lower-case, accents removed: "Éric" matches "eric". */
export const fold = (s: string): string => s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();

export interface Choice {
  value: Json;
  label: string;
  subtitle?: string;
  icon?: string;
}

/** The choices whose label contains `query` (case- and accent-insensitive); all of them for an empty query. */
export function matching<T extends { label: string }>(choices: T[], query: string): T[] {
  const q = fold(query.trim());
  return q ? choices.filter((c) => fold(c.label).includes(q)) : choices;
}

/** `suggestions` as choices: `[{value, label}]`, anything else dropped. */
export function suggestionChoices(v: Json): Choice[] {
  return Array.isArray(v) ? v.filter(isMap).map((o) => ({ value: (o.value ?? null) as Json, label: typeof o.label === "string" ? o.label : String(o.value ?? "") })) : [];
}

/** Searchable by default above 12 options. */
export const isSearchable = (searchable: unknown, count: number): boolean => (typeof searchable === "boolean" ? searchable : count > 12);
