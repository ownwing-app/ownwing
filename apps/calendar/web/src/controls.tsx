// The form controls of both apps, drawn in the shell's menu (the `.menu` Files uses everywhere): a
// choice from a short list opens a menu with a check on the current one (`Select`), a day opens a
// month (`DateField`), a time of day opens an hour and a minute column (`TimeField`). No native
// <select> or date/time input: their pop-ups are the browser's, not OwnWing's.
import { useEffect, useRef, useState, type ReactNode } from "react";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import * as Popover from "@radix-ui/react-popover";
import { addMonths, dayMonthYear, hourLabel, monthYear, parseYmd, startOfMonth, ymd } from "./format";
import { MiniGrid } from "./calendar/views";
import { CaretDown, CaretLeft, CaretRight, Check } from "./icons";
import { dir, t } from "./i18n";

export interface Option<T extends string | number> {
  value: T;
  label: string;
  /** a second line under the label */
  hint?: string;
}

/** The control's look: `chip` is a grey pill in a form row; `value` is the row's value in `--ink-3`, as Settings draws it. */
type Look = "chip" | "value";

/** A choice from a short list, as a menu: the trigger shows the chosen label, the menu opens under it
 *  (as wide as the trigger at least), the current choice has the check, and a long list scrolls. */
export function Select<T extends string | number>({
  value,
  onChange,
  options,
  label,
  look = "chip",
  disabled,
  className,
}: {
  value: T;
  onChange: (v: T) => void;
  options: Option<T>[];
  /** names the control for screen readers */
  label: string;
  look?: Look;
  disabled?: boolean;
  className?: string;
}) {
  const current = options.find((o) => o.value === value);
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild disabled={disabled}>
        <button type="button" className={`drop-btn ${look}${className ? ` ${className}` : ""}`} aria-label={label} title={label}>
          <span className="drop-text">{current?.label ?? ""}</span>
          <CaretDown size={14} />
        </button>
      </Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content
          className="menu select-menu"
          align="end"
          sideOffset={8}
          collisionPadding={12}
          data-overlay-open
          onCloseAutoFocus={(e) => e.preventDefault()}
        >
          {options.map((o) => (
            <Dropdown.Item key={o.value} ref={o.value === value ? (el: HTMLDivElement | null) => el?.scrollIntoView({ block: "center" }) : undefined} className="menu-item" onSelect={() => onChange(o.value)}>
              <span className="menu-check">{o.value === value && <Check size={15} weight="bold" />}</span>
              <span className="menu-text">
                {o.label}
                {o.hint && <span className="menu-hint">{o.hint}</span>}
              </span>
            </Dropdown.Item>
          ))}
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}

/** A popover panel under a chip. */
function Panel({ trigger, label, children, onOpen }: { trigger: ReactNode; label: string; children: (close: () => void) => ReactNode; onOpen?: () => void }) {
  const [open, setOpen] = useState(false);
  return (
    <Popover.Root
      open={open}
      onOpenChange={(o) => {
        setOpen(o);
        if (o) onOpen?.();
      }}
    >
      <Popover.Trigger asChild>
        <button type="button" className="drop-btn chip" aria-label={label} title={label}>
          {trigger}
        </button>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content className="menu pop-menu" align="end" sideOffset={8} collisionPadding={12} data-overlay-open dir={dir()} onCloseAutoFocus={(e) => e.preventDefault()}>
          {children(() => setOpen(false))}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

/** A day (`YYYY-MM-DD`), picked in a month. */
export function DateField({ value, onChange, min, label }: { value: string; onChange: (v: string) => void; min?: string; label: string }) {
  const day = parseYmd(value);
  const [month, setMonth] = useState(() => startOfMonth(day));
  const lowest = min ? parseYmd(min) : null;
  return (
    <Panel label={label} trigger={<span className="drop-text">{dayMonthYear(day)}</span>} onOpen={() => setMonth(startOfMonth(parseYmd(value)))}>
      {(close) => (
        <div className="month-pop">
          <div className="mini-head">
            <strong>{monthYear(month)}</strong>
            <button type="button" className="icon-btn small flip" onClick={() => setMonth(addMonths(month, -1))} aria-label={t("calendar.nav.prev_month", "Previous month")}>
              <CaretLeft size={16} />
            </button>
            <button type="button" className="icon-btn small flip" onClick={() => setMonth(addMonths(month, 1))} aria-label={t("calendar.nav.next_month", "Next month")}>
              <CaretRight size={16} />
            </button>
          </div>
          <MiniGrid
            month={month}
            selected={day}
            onPick={(d) => {
              if (lowest && ymd(d) < ymd(lowest)) return;
              onChange(ymd(d));
              close();
            }}
          />
        </div>
      )}
    </Panel>
  );
}

const HOURS = Array.from({ length: 24 }, (_, i) => i);
const MINUTES = Array.from({ length: 12 }, (_, i) => i * 5);
const pad = (n: number) => String(n).padStart(2, "0");

/** A time of day (`HH:MM`, five-minute steps), picked in an hour column and a minute column. */
export function TimeField({ value, onChange, label }: { value: string; onChange: (v: string) => void; label: string }) {
  const [h, m] = value.split(":").map(Number);
  const shown = new Date(2000, 0, 1, h, m);
  const minutes = MINUTES.includes(m) ? MINUTES : [...MINUTES, m].sort((a, b) => a - b);
  return (
    <Panel label={label} trigger={<span className="drop-text figures">{fmtTime(shown)}</span>}>
      {() => (
        <div className="time-pop">
          <Column label={t("calendar.time.hour", "Hour")} items={HOURS.map((x) => ({ key: x, text: hourLabel(new Date(2000, 0, 1, x)), on: x === h }))} onPick={(x) => onChange(`${pad(x)}:${pad(m)}`)} />
          <Column label={t("calendar.time.minute", "Minute")} items={minutes.map((x) => ({ key: x, text: `:${pad(x)}`, on: x === m }))} onPick={(x) => onChange(`${pad(h)}:${pad(x)}`)} />
        </div>
      )}
    </Panel>
  );
}

const fmtTime = (d: Date) => new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" }).format(d);

function Column({ items, onPick, label }: { items: { key: number; text: string; on: boolean }[]; onPick: (n: number) => void; label: string }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const on = box.current?.querySelector<HTMLElement>("[aria-checked=true]");
    if (on && box.current) box.current.scrollTop = on.offsetTop - box.current.clientHeight / 2 + on.offsetHeight / 2;
  }, []);
  return (
    <div
      ref={box}
      className="time-col"
      role="radiogroup"
      aria-label={label}
      onKeyDown={(e) => {
        if (e.key !== "ArrowDown" && e.key !== "ArrowUp") return;
        e.preventDefault();
        const btns = [...e.currentTarget.querySelectorAll<HTMLElement>("button")];
        const at = btns.indexOf(document.activeElement as HTMLElement);
        btns[Math.min(btns.length - 1, Math.max(0, at + (e.key === "ArrowDown" ? 1 : -1)))]?.focus();
      }}
    >
      {items.map((i) => (
        <button type="button" key={i.key} className="time-item figures" role="radio" aria-checked={i.on} data-on={i.on || undefined} onClick={() => onPick(i.key)}>
          {i.text}
        </button>
      ))}
    </div>
  );
}
