// A combobox (README § 4.12.2): a text input that filters a listbox. Searchable pickers use it for one choice,
// token fields for their suggestions (`Listbox`). Keyboard: arrows move, Enter picks, Escape closes.
import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react";
import { fold, matching, type Choice } from "../runtime/combo.ts";
import { Icon } from "./icons.tsx";
import { t } from "../i18n/index.ts";

export const keyOf = (v: unknown): string => JSON.stringify(v ?? null);

export function Listbox({ id, choices, active, selected, loading, onPick, onEnd, onHover }: { id: string; choices: Choice[]; active: number; selected?: string; loading?: boolean; onPick: (c: Choice) => void; onEnd?: () => void; onHover?: (i: number) => void }) {
  const ref = useRef<HTMLUListElement>(null);
  useEffect(() => {
    ref.current?.querySelector<HTMLElement>(`[id="${id}-${active}"]`)?.scrollIntoView?.({ block: "nearest" });
  }, [active, id]);
  return (
    <ul
      ref={ref}
      id={id}
      role="listbox"
      className="ow-listbox"
      onMouseDown={(e) => e.preventDefault()}
      onScroll={(e) => {
        const el = e.currentTarget;
        if (onEnd && el.scrollTop + el.clientHeight >= el.scrollHeight - 24) onEnd();
      }}
    >
      {choices.map((c, i) => (
        <li key={`${keyOf(c.value)}:${i}`} id={`${id}-${i}`} role="option" aria-selected={selected === keyOf(c.value)} className={`ow-option${i === active ? " is-active" : ""}`} onMouseMove={() => onHover?.(i)} onClick={() => onPick(c)}>
          {c.icon ? <Icon name={c.icon} size={20} /> : null}
          <span className="ow-option-text">
            <span>{c.label}</span>
            {c.subtitle ? <small>{c.subtitle}</small> : null}
          </span>
          {selected === keyOf(c.value) ? <Icon name="check" size={18} style={{ color: "var(--accent-text)" }} /> : null}
        </li>
      ))}
      {loading ? <li role="presentation" className="ow-option-loading" aria-label={t("ui.loading", "Loading")}><span className="ow-spinner" /></li> : null}
      {!loading && choices.length === 0 ? <li role="presentation" className="ow-option-empty">{t("ui.combo.empty", "No results")}</li> : null}
    </ul>
  );
}

export interface ComboboxProps {
  inputId: string;
  choices: Choice[];
  value: unknown;
  placeholder?: string;
  /** the server filters (`search`): the choices are shown as they are */
  remote?: boolean;
  loading?: boolean;
  /** the typed text, as it changes (the caller debounces) */
  onQuery?: (q: string) => void;
  onPick: (c: Choice) => void;
  onEnd?: () => void;
  invalid?: boolean;
  describedBy?: string;
  onBlur?: () => void;
  autoFocus?: boolean;
}

export function Combobox(p: ComboboxProps) {
  const lid = useId();
  const [open, setOpen] = useState(false);
  const [query, setQuery] = useState<string | null>(null);
  const [active, setActive] = useState(0);
  const labels = useRef(new Map<string, string>());
  for (const c of p.choices) labels.current.set(keyOf(c.value), c.label);
  const chosen = labels.current.get(keyOf(p.value));
  const shown = p.remote || query === null ? p.choices : matching(p.choices, query);
  const text = query ?? (p.value === null || p.value === undefined || p.value === "" ? "" : chosen ?? "");
  const close = () => {
    setOpen(false);
    setQuery(null);
  };
  const pick = (c: Choice) => {
    labels.current.set(keyOf(c.value), c.label);
    p.onPick(c);
    close();
  };
  const key = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (!open) return setOpen(true);
      const n = shown.length;
      if (n) setActive((a) => (a + (e.key === "ArrowDown" ? 1 : -1) + n) % n);
    } else if (e.key === "Enter" && open) {
      e.preventDefault();
      const c = shown[active];
      if (c) pick(c);
    } else if (e.key === "Escape" && open) {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  };
  return (
    <div className="ow-combo">
      <input
        id={p.inputId}
        className="ow-input"
        type="text"
        role="combobox"
        aria-autocomplete="list"
        aria-expanded={open}
        aria-controls={open ? lid : undefined}
        aria-activedescendant={open && shown[active] ? `${lid}-${active}` : undefined}
        aria-invalid={p.invalid ? true : undefined}
        aria-describedby={p.describedBy}
        autoComplete="off"
        autoCapitalize="off"
        spellCheck={false}
        autoFocus={p.autoFocus}
        placeholder={p.placeholder}
        value={text}
        onFocus={(e) => {
          setOpen(true);
          e.currentTarget.select();
        }}
        onChange={(e) => {
          setQuery(e.target.value);
          setActive(0);
          setOpen(true);
          p.onQuery?.(e.target.value);
        }}
        onKeyDown={key}
        onBlur={() => {
          close();
          p.onBlur?.();
        }}
      />
      <span className="ow-combo-caret" aria-hidden><Icon name="chevronDown" size={18} /></span>
      {open ? <Listbox id={lid} choices={shown} active={active} selected={keyOf(p.value)} loading={p.loading} onPick={pick} onEnd={p.onEnd} onHover={setActive} /> : null}
    </div>
  );
}

export { fold };
