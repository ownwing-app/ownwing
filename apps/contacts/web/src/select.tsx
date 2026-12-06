// A value picked from a short list, in the design system's menu (the same `.menu` as every other
// menu here and in Files): a check on the chosen item, arrows and type-ahead from Radix, the list
// as wide as its button. Never a native <select>: its popup can't wear the menu's look.
import * as Dropdown from "@radix-ui/react-dropdown-menu";
import { Check, CaretDown } from "./icons";
import { dir } from "./i18n";

export interface Option {
  value: string;
  label: string;
}

/** `row`: the value at the end of a settings row. `field`: a form control as tall as a `.field`. */
export function Select({ value, onChange, options, label, variant = "field", className = "" }: { value: string; onChange: (v: string) => void; options: Option[]; label: string; variant?: "row" | "field"; className?: string }) {
  const shown = options.find((o) => o.value === value) ?? options[0];
  return (
    <Dropdown.Root dir={dir()} modal={false}>
      <Dropdown.Trigger asChild>
        <button type="button" className={`${variant === "row" ? "picker" : "field select"} ${className}`.trim()} aria-label={`${label}: ${shown?.label ?? ""}`}>
          <span className="select-text">{shown?.label}</span>
          <CaretDown size={variant === "row" ? 14 : 16} />
        </button>
      </Dropdown.Trigger>
      <Dropdown.Portal>
        <Dropdown.Content className="menu select-menu" align={variant === "row" ? "end" : "start"} sideOffset={8} collisionPadding={12}>
          <Dropdown.RadioGroup value={value} onValueChange={onChange}>
            {options.map((o) => (
              <Dropdown.RadioItem key={o.value} value={o.value} className="menu-item">
                <span className="menu-check">
                  <Dropdown.ItemIndicator>
                    <Check size={15} weight="bold" />
                  </Dropdown.ItemIndicator>
                </span>
                {o.label}
              </Dropdown.RadioItem>
            ))}
          </Dropdown.RadioGroup>
        </Dropdown.Content>
      </Dropdown.Portal>
    </Dropdown.Root>
  );
}
