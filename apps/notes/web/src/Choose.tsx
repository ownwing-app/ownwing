// A value picked from a short list, in the design system's menu (the same .menu as every other
// dropdown: radio items, a check on the chosen one, arrows and type-ahead from Radix), never a
// native <select>. Three looks: "value" (a settings row's value), "pill" (a role next to a person)
// and "field" (a full-width field that picks and resets, like "Add someone").
import type { ReactNode } from "react";
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import { Check, CaretDown } from "./icons";
import { dir } from "./i18n";

export interface Option {
  value: string;
  label: ReactNode;
  icon?: ReactNode;
}

export function Choose({
  value,
  options,
  onChange,
  label,
  look = "value",
  placeholder,
  disabled,
}: {
  value: string;
  options: Option[];
  onChange: (value: string) => void;
  label: string;
  look?: "value" | "pill" | "field";
  placeholder?: string;
  disabled?: boolean;
}) {
  const current = options.find((o) => o.value === value);
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild disabled={disabled}>
        <button type="button" className={`choose choose-${look}`} aria-label={label} title={label}>
          <span className="choose-text">{current?.label ?? placeholder}</span>
          <CaretDown size={look === "field" ? 16 : 14} />
        </button>
      </Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content className="menu choose-menu" align={look === "field" ? "start" : "end"} sideOffset={6} collisionPadding={12}>
          <Dropdown.RadioGroup value={value} onValueChange={onChange}>
            {options.map((o) => (
              <Dropdown.RadioItem key={o.value} value={o.value} className="menu-item">
                {o.icon}
                <span className="menu-grow">{o.label}</span>
                <span className="menu-check">{o.value === value && <Check size={15} weight="bold" />}</span>
              </Dropdown.RadioItem>
            ))}
          </Dropdown.RadioGroup>
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}
