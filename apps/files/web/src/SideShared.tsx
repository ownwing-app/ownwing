// The sidebar's sharing group under the places: the family space, the links, and the shortcuts to
// items shared with this person (starred in Shared with me).
import { FileIcon } from "./filelook";
import { HomeSmile, Link as LinkIcon } from "./icons";
import { link, useLocation } from "./router";
import { sharedPath } from "./pages/Shared";
import { useShared } from "./sharing";
import { t } from "./i18n";

export function SideShared({ open }: { open: boolean }) {
  const s = useShared();
  const path = useLocation().split("?")[0];
  const cuts = (s.items ?? []).filter((i) => i.shortcut);
  const rows: { to: string; label: string; icon: React.ReactNode }[] = [];
  if (s.family) rows.push({ to: "/family", label: t("files.family.name", "Family"), icon: <HomeSmile size={20} /> });
  rows.push({ to: "/links", label: t("files.place.links", "Links"), icon: <LinkIcon size={20} /> });
  for (const c of cuts) rows.push({ to: sharedPath(c.id), label: c.node.name, icon: <FileIcon node={c.node} size={20} /> });
  return (
    <nav className="side-nav side-shared" aria-label={t("files.sharing", "Sharing")}>
      <h2 className="side-title">{t("files.sharing", "Sharing")}</h2>
      {rows.map((r) => {
        const on = path === r.to || path.startsWith(`${r.to}/`);
        return (
          <a key={r.to} href={r.to} className="side-item" data-active={on} aria-current={on ? "page" : undefined} onClick={(e) => link(e, r.to)} title={open ? undefined : r.label}>
            {r.icon}
            <span className="side-label">
              <bdi>{r.label}</bdi>
            </span>
          </a>
        );
      })}
    </nav>
  );
}
