import type { ToolbarItem } from "@ownwing/sdk/ui";
import { str } from "@ownwing/sdk/ui";
import { truthyJson } from "../runtime/values.ts";
import { badgeText } from "../runtime/badge.ts";
import { Icon } from "./icons.tsx";
import { Menu, resolveMenu, useMenuState } from "./menu.tsx";
import { useEval } from "./context.tsx";
import { useRun } from "./frame.tsx";
import { MenuShortcuts, Shortcut, shortcutInfo } from "./shortcuts.tsx";
import { t } from "../i18n/index.ts";

/** A screen's or sheet's toolbar: primary items as buttons, secondary ones in the "…" menu (README § 4.4). */
export function Toolbar({ items }: { items: ToolbarItem[] | undefined }) {
  const x = useEval();
  const run = useRun("toolbar");
  const shown = (items ?? []).filter((i) => i.if === undefined || truthyJson(x.val(i.if)));
  const primary = shown.filter((i) => (i.placement ?? "primary") === "primary");
  const secondary = shown.filter((i) => i.placement === "secondary");
  const more = useMenuState();
  const off = (i: ToolbarItem) => i.disabled !== undefined && truthyJson(x.val(i.disabled));
  const keys = (i: ToolbarItem) => (i.shortcut === undefined ? null : <Shortcut key={`k${i.id ?? i.label}`} keys={i.shortcut} enabled={!off(i)} run={() => void run(i.action)} />);
  return (
    <div className="ow-toolbar" role="toolbar">
      {shown.filter((i) => i.shortcut !== undefined && !i.menu).map(keys)}
      {shown.filter((i) => i.menu).map((i) => <MenuShortcuts key={`m${i.id ?? i.label}`} items={resolveMenu(i.menu, x.val)} run={(a) => void run(a)} />)}
      {primary.map((i, n) => (i.menu ? <ItemMenu key={i.id ?? n} item={i} /> : <Tool key={i.id ?? n} item={i} />))}
      {secondary.length ? (
        <>
          <button type="button" className="ow-tool is-icon" title={t("ui.more", "More")} aria-label={t("ui.more", "More")} aria-haspopup="menu" aria-expanded={!!more.anchor} onClick={(e) => more.openAt({ el: e.currentTarget })}>
            <Icon name="more" size={22} />
          </button>
          {more.anchor ? (
            <Menu
              anchor={more.anchor}
              onClose={more.close}
              items={secondary.map((i) => ({ label: str(x.val(i.label)), icon: i.icon, destructive: i.role === "destructive", disabled: off(i), action: i.action, shortcut: i.shortcut, sub: i.menu ? resolveMenu(i.menu, x.val) : undefined }))}
              onPick={(a) => { more.close(); void run(a); }}
            />
          ) : null}
        </>
      ) : null}
    </div>
  );
}

/** One toolbar button: its icon or label, a badge, its shortcut in the tooltip and `aria-keyshortcuts`. */
function Tool({ item: i }: { item: ToolbarItem }) {
  const x = useEval();
  const run = useRun("toolbar");
  const label = str(x.val(i.label));
  const glyph = x.val(i.icon);
  const icon = typeof glyph === "string" ? glyph : undefined;
  const badge = badgeText(x.val(i.badge));
  const keys = shortcutInfo(i.shortcut);
  const spoken = badge === null ? label : badge === "" ? t("ui.badge.dot", "{label}, new", { label }) : `${label}, ${badge}`;
  return (
    <button
      type="button"
      className={`ow-tool${icon ? " is-icon" : ""}${i.role === "destructive" ? " is-danger" : ""}${badge !== null ? " has-badge" : ""}`}
      title={keys.glyphs ? `${label} (${keys.glyphs})` : label}
      aria-label={icon || badge !== null ? spoken : undefined}
      aria-keyshortcuts={keys.aria}
      disabled={i.disabled !== undefined && truthyJson(x.val(i.disabled))}
      onClick={() => void run(i.action)}
    >
      {icon ? <Icon name={icon} size={22} /> : label}
      {badge !== null ? <span className={`ow-badge${badge === "" ? " is-dot" : ""}`} aria-hidden>{badge}</span> : null}
    </button>
  );
}

function ItemMenu({ item }: { item: ToolbarItem }) {
  const x = useEval();
  const run = useRun("toolbar");
  const menu = useMenuState();
  const label = str(x.val(item.label));
  const badge = badgeText(x.val(item.badge));
  return (
    <>
      <button type="button" className={`ow-tool${item.icon ? " is-icon" : ""}${badge !== null ? " has-badge" : ""}`} title={label} aria-label={item.icon || badge !== null ? (badge === null ? label : badge === "" ? t("ui.badge.dot", "{label}, new", { label }) : `${label}, ${badge}`) : undefined} aria-haspopup="menu" onClick={(e) => menu.openAt({ el: e.currentTarget })}>
        {item.icon ? <Icon name={item.icon} size={22} /> : label}
        {badge !== null ? <span className={`ow-badge${badge === "" ? " is-dot" : ""}`} aria-hidden>{badge}</span> : null}
      </button>
      {menu.anchor ? <Menu anchor={menu.anchor} onClose={menu.close} items={resolveMenu(item.menu, x.val)} onPick={(a) => { menu.close(); void run(a); }} /> : null}
    </>
  );
}
