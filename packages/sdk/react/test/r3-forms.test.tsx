// Revision 3 inputs: the pure rules (tokens, suggestions, options) and the token and combobox components in jsdom.
import { act, createElement, useState } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import { commitToken, commitsOn, fold, isSearchable, matching, maxItems, suggestionChoices, validToken } from "../src/runtime/combo.ts";
import { TokensInput } from "../src/ui/tokens.tsx";
import { Combobox } from "../src/ui/combobox.tsx";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe("tokens: the rules", () => {
  it("commits trimmed text and drops empty, duplicate and over-limit ones", () => {
    expect(commitToken([], "  a@b.example ")).toEqual(["a@b.example"]);
    const t = ["x"];
    expect(commitToken(t, "   ")).toBe(t);
    expect(commitToken(t, "x")).toBe(t);
    expect(commitToken(["x"], "y", 1)).toEqual(["x"]);
  });
  it("Enter and comma commit; a space only for email", () => {
    expect(commitsOn("Enter", "text")).toBe(true);
    expect(commitsOn(",", "url")).toBe(true);
    expect(commitsOn(" ", "email")).toBe(true);
    expect(commitsOn(" ", "text")).toBe(false);
  });
  it("checks email and url tokens", () => {
    expect(validToken("ada@example.com", "email")).toBe(true);
    for (const bad of ["ada", "ada@", "@example.com", "a b@example.com", "ada@-x.example"]) expect(validToken(bad, "email")).toBe(false);
    expect(validToken("https://example.com/x?y=1", "url")).toBe(true);
    for (const bad of ["example.com", "ftp://example.com", "https://", "https://exa mple.com"]) expect(validToken(bad, "url")).toBe(false);
    expect(validToken("anything at all", "text")).toBe(true);
  });
  it("bounds maxItems to 1–100, default 100", () => {
    expect([maxItems(undefined), maxItems(0), maxItems(500), maxItems(10.7)]).toEqual([100, 1, 100, 10]);
  });
});

describe("suggestions and options", () => {
  it("matches case- and accent-insensitively on the label", () => {
    expect(fold("Éric")).toBe("eric");
    const cs = [{ label: "Éric Dupont" }, { label: "Ada" }];
    expect(matching(cs, "eric")).toEqual([cs[0]]);
    expect(matching(cs, "ADA")).toEqual([cs[1]]);
    expect(matching(cs, "  ")).toBe(cs);
  });
  it("reads suggestions and the searchable default", () => {
    expect(suggestionChoices([{ value: "a@x.example", label: "Ada" }, 3, { value: 1 }] as never)).toEqual([{ value: "a@x.example", label: "Ada" }, { value: 1, label: "1" }]);
    expect([isSearchable(undefined, 12), isSearchable(undefined, 13), isSearchable(false, 50), isSearchable(true, 2)]).toEqual([false, true, false, true]);
  });
});

function mount(node: React.ReactElement) {
  const el = document.createElement("div");
  document.body.appendChild(el);
  const root = createRoot(el);
  act(() => root.render(node));
  return { el, unmount: () => act(() => root.unmount()) };
}
const type = (input: HTMLInputElement, text: string) =>
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!;
    set.call(input, text);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
const press = (input: HTMLElement, key: string) => act(() => void input.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true })));
afterEach(() => void (document.body.innerHTML = ""));

function Tokens(p: { kind?: "text" | "email" | "url"; max?: number; seen?: string[][] }) {
  const [v, setV] = useState<string[]>([]);
  return createElement(TokensInput, { inputId: "t", tokens: v, kind: p.kind ?? "text", max: p.max ?? 100, suggestions: [{ value: "ada@example.com", label: "Ada Lovelace" }, { value: "bob@example.com", label: "Bob" }], onChange: (n: string[]) => (p.seen?.push(n), setV(n)) });
}

describe("<TokensInput>", () => {
  it("turns Enter and comma into chips, removes with Backspace and the button, marks bad emails", () => {
    const seen: string[][] = [];
    const { el } = mount(createElement(Tokens, { kind: "email", seen }));
    const input = el.querySelector("input")!;
    type(input, "ada@example.com");
    press(input, "Enter");
    type(input, "oops");
    press(input, ",");
    expect([...el.querySelectorAll(".ow-token")].map((c) => c.textContent)).toEqual(["ada@example.com", "oops"]);
    expect(el.querySelector(".ow-token.is-invalid")?.getAttribute("data-token")).toBe("oops");
    press(input, "Backspace");
    expect(el.querySelectorAll(".ow-token").length).toBe(1);
    act(() => el.querySelector<HTMLButtonElement>("button[aria-label='Remove ada@example.com']")!.click());
    expect(seen.at(-1)).toEqual([]);
  });
  it("offers suggestions as a listbox and picks one with the keyboard", () => {
    const { el } = mount(createElement(Tokens, { kind: "email" }));
    const input = el.querySelector("input")!;
    type(input, "lovel");
    expect(el.querySelectorAll("[role=option]").length).toBe(1);
    press(input, "ArrowDown");
    press(input, "Enter");
    expect(el.querySelector(".ow-token")?.getAttribute("data-token")).toBe("ada@example.com");
    expect(el.querySelector("[role=listbox]")).toBeNull();
  });
  it("stops adding at maxItems", () => {
    const { el } = mount(createElement(Tokens, { max: 1 }));
    const input = el.querySelector("input")!;
    type(input, "a");
    press(input, "Enter");
    expect(input.disabled).toBe(true);
  });
});

describe("<Combobox>", () => {
  const choices = [{ value: "c1", label: "Sample Client", subtitle: "Lyon" }, { value: "c2", label: "Northwind" }];
  function Host(p: { remote?: boolean; onQuery?: (q: string) => void; picked?: unknown[] }) {
    const [v, setV] = useState<unknown>(null);
    return createElement(Combobox, { inputId: "c", choices, value: v, remote: p.remote, onQuery: p.onQuery, onPick: (c) => (p.picked?.push(c.value), setV(c.value)) });
  }
  it("is a combobox that filters locally, picks by keyboard and shows the chosen label", () => {
    const picked: unknown[] = [];
    const { el } = mount(createElement(Host, { picked }));
    const input = el.querySelector("input")!;
    expect(input.getAttribute("role")).toBe("combobox");
    expect(input.getAttribute("aria-autocomplete")).toBe("list");
    act(() => input.focus());
    expect(input.getAttribute("aria-expanded")).toBe("true");
    type(input, "north");
    expect(el.querySelectorAll("[role=option]").length).toBe(1);
    expect(input.getAttribute("aria-activedescendant")).toBeTruthy();
    press(input, "Enter");
    expect(picked).toEqual(["c2"]);
    expect(input.value).toBe("Northwind");
    expect(input.getAttribute("aria-expanded")).toBe("false");
  });
  it("shows the server's choices as they are when remote, and reports the typed text", () => {
    const q = vi.fn();
    const { el } = mount(createElement(Host, { remote: true, onQuery: q }));
    const input = el.querySelector("input")!;
    act(() => input.focus());
    type(input, "zzz");
    expect(q).toHaveBeenCalledWith("zzz");
    expect(el.querySelectorAll("[role=option]").length).toBe(2);
  });
  it("Escape closes the list", () => {
    const { el } = mount(createElement(Host, {}));
    const input = el.querySelector("input")!;
    act(() => input.focus());
    press(input, "Escape");
    expect(el.querySelector("[role=listbox]")).toBeNull();
  });
});
