// A `tokens` field (README § 4.12.2): chips and an input in one bordered box, suggestions as a listbox.
import { useId, useRef, useState, type KeyboardEvent } from "react";
import { commitToken, commitsOn, matching, validToken, type Choice, type TokenKind } from "../runtime/combo.ts";
import { Icon } from "./icons.tsx";
import { Listbox } from "./combobox.tsx";
import { t } from "../i18n/index.ts";

export function TokensInput(p: {
  inputId: string;
  tokens: string[];
  kind: TokenKind;
  max: number;
  placeholder?: string;
  suggestions: Choice[];
  onChange: (tokens: string[]) => void;
  invalid?: boolean;
  describedBy?: string;
  onBlur?: () => void;
  autoFocus?: boolean;
}) {
  const lid = useId();
  const input = useRef<HTMLInputElement>(null);
  const [text, setText] = useState("");
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(-1);
  const offered = open && text.trim() ? matching(p.suggestions, text).filter((c) => !p.tokens.includes(String(c.value))) : [];
  const commit = (raw: string) => {
    const next = commitToken(p.tokens, raw, p.max);
    if (next !== p.tokens) p.onChange(next);
    setText("");
    setActive(-1);
  };
  const key = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      if (!offered.length) return;
      e.preventDefault();
      setActive((a) => (a + (e.key === "ArrowDown" ? 1 : -1) + offered.length) % offered.length);
    } else if (e.key === "Escape" && open) {
      e.stopPropagation();
      setOpen(false);
    } else if (e.key === "Enter" && active >= 0 && offered[active]) {
      e.preventDefault();
      commit(String(offered[active]!.value));
    } else if (commitsOn(e.key, p.kind)) {
      if (text.trim() || e.key === "Enter") e.preventDefault();
      commit(text);
    } else if (e.key === "Backspace" && text === "" && p.tokens.length) {
      p.onChange(p.tokens.slice(0, -1));
    }
  };
  const full = p.tokens.length >= p.max;
  return (
    <div className={`ow-tokens${p.invalid ? " is-invalid" : ""}`} onClick={() => input.current?.focus()}>
      {p.tokens.map((tok) => {
        const bad = !validToken(tok, p.kind);
        return (
          <span key={tok} className={`ow-token${bad ? " is-invalid" : ""}`} data-token={tok}>
            <span className="ow-token-text" dir={p.kind === "text" ? undefined : "ltr"}>{tok}</span>
            <button type="button" className="ow-token-remove" aria-label={t("ui.tokens.remove", "Remove {token}", { token: tok })} onClick={(e) => { e.stopPropagation(); p.onChange(p.tokens.filter((x) => x !== tok)); input.current?.focus(); }}>
              <Icon name="close" size={14} />
            </button>
          </span>
        );
      })}
      <input
        ref={input}
        id={p.inputId}
        className="ow-tokens-input"
        type="text"
        role="combobox"
        aria-autocomplete="list"
        aria-expanded={offered.length > 0}
        aria-controls={offered.length ? lid : undefined}
        aria-activedescendant={offered.length && active >= 0 ? `${lid}-${active}` : undefined}
        aria-invalid={p.invalid ? true : undefined}
        aria-describedby={p.describedBy}
        inputMode={p.kind === "email" ? "email" : p.kind === "url" ? "url" : undefined}
        dir={p.kind === "text" ? undefined : "ltr"}
        autoComplete="off"
        autoCapitalize="off"
        spellCheck={false}
        autoFocus={p.autoFocus}
        disabled={full}
        placeholder={p.tokens.length ? undefined : p.placeholder}
        value={text}
        onChange={(e) => {
          const v = e.target.value;
          setText(v);
          setOpen(true);
          setActive(-1);
        }}
        onKeyDown={key}
        onBlur={() => {
          if (text.trim()) commit(text);
          setOpen(false);
          p.onBlur?.();
        }}
      />
      {offered.length ? <Listbox id={lid} choices={offered} active={active} onPick={(c) => commit(String(c.value))} onHover={setActive} /> : null}
    </div>
  );
}
