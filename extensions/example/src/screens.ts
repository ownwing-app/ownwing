import { act, button, detail, expr, field, form, list, repeat, row, screen, section, type Block, type ScreenDocument } from "@ownwing/sdk/ui";
import type { Translator } from "@ownwing/sdk/i18n";
import type { Link } from "./storage.js";

/**
 * Links' screens, as data (packages/contracts/ui/README.md): the web, the iPhone and Android draw them with
 * their own native controls, so Links has no UI code of its own. Built with the SDK's builders
 * (`@ownwing/sdk/ui`) and answered by `GET /api/ui/...` in src/app.ts, which checks each one with
 * the validator before it leaves. Every word goes through `t.t(id, English)` in the person's
 * language (src/i18n.ts; the ownwing-i18n skill): a document is built per request.
 *
 * A screen reads the JSON API (`/api/links`, the same one the phone's module decodes); what changes
 * the data calls it with an `http` action; `events` refreshes every screen when anything changes.
 */

export type Where = "shared" | "mine";

/** A string as an expression literal: translated text goes into expressions through this, never by hand. */
const lit = (s: string) => JSON.stringify(s);

/** What the screens say about who may do what. */
export type Viewer = { canEdit: boolean };

const SOURCE = { url: "/api/links", on: ["changed"] };

/** The first screen: both lists (shared first), search, swipe to copy or remove, + to add. */
export function homeScreen(t: Translator): ScreenDocument {
  const noMatch = t.t("links.search.none", "Nothing matches “{query}”.", { query: "{query}" });
  const section_ = (where: Where): Block => {
    const match = expr(`filter(data.lists.${where}, l => contains(lower(l.title + " " + l.url), lower(trim(state.query))))`);
    const canChange = where === "mine" ? "true" : "data.lists.viewer.canEdit";
    const none = where === "shared" ? t.t("links.shared.empty", "Nothing shared yet.") : t.t("links.mine.empty", "Nothing saved yet. Only you can see these.");
    return section(
      [
        repeat({
          items: match,
          key: expr("link.id"),
          as: "link",
          template: row({
            title: "=link.title",
            subtitle: where === "shared"
              ? `=replace(replace(${lit(t.t("links.added_by", "{host} · added by {name}", { host: "{host}", name: "{name}" }))}, "{host}", split(link.url, "/")[2]), "{name}", link.addedBy)`
              : '=split(link.url, "/")[2]',
            accessory: "chevron",
            onTap: act.navigate(`='/api/ui/links/${where}/' + link.id`),
            leadingSwipe: [{ label: t.t("links.copy", "Copy"), icon: "copy", tint: "accent", action: act.copy("=link.url", t.t("links.copied", "Link copied")) }],
            swipe: [
              {
                label: t.t("links.remove", "Remove"),
                icon: "trash",
                role: "destructive",
                if: expr(canChange),
                action: act.confirm({
                  title: t.t("links.remove.confirm", "Remove this link?"),
                  message: "=link.title",
                  confirm: t.t("links.remove", "Remove"),
                  role: "destructive",
                  then: act.http({ method: "DELETE", path: `='/api/links/${where}/' + link.id`, refresh: ["lists"] }),
                }),
              },
            ],
          }),
        }),
      ],
      {
        header: where === "shared" ? t.t("links.shared.title", "Shared with everyone") : t.t("links.mine.title", "Just yours"),
        footer: `=if(not isEmpty(data.lists.${where}) and isEmpty(${match.slice(1)}), replace(${lit(noMatch)}, "{query}", trim(state.query)), if(isEmpty(data.lists.${where}) and not status.lists.loading, ${lit(none)}, ""))`,
      },
    );
  };
  return screen({
    title: "Links",
    largeTitle: true,
    state: { query: "" },
    data: { lists: SOURCE },
    events: { url: "/api/ui/events" },
    search: { bind: "query", placeholder: t.t("links.search.placeholder", "Search your links") },
    toolbar: [{ id: "add", label: t.t("links.add", "Add a link"), icon: "add", placement: "primary", action: act.navigate("/api/ui/links/new", "sheet") }],
    body: list([section_("shared"), section_("mine")], { onRefresh: act.refresh(["lists"]) }),
  });
}

/** One link: its address (tap to open, copy), who added it, edit and remove when this person may. */
export function linkScreen(t: Translator, where: Where, link: Link, canChange: boolean): ScreenDocument {
  const https = link.url.startsWith("https://");
  const path = `/api/links/${where}/${link.id}`;
  return screen({
    title: link.title,
    data: { link: { url: path, on: ["changed"] } },
    events: { url: "/api/ui/events" },
    toolbar: [
      ...(canChange ? [{ id: "edit", label: t.t("links.edit", "Edit"), icon: "edit" as const, placement: "primary" as const, action: act.navigate(`/api/ui/links/${where}/${link.id}/edit`, "sheet") }] : []),
      { id: "share", label: t.t("links.share", "Share"), icon: "share", placement: "secondary", action: act.share({ title: "=data.link.title", url: "=data.link.url" }) },
    ],
    body: detail({
      title: "=coalesce(data.link.title, " + lit(link.title) + ")",
      subtitle: '=split(coalesce(data.link.url, ""), "/")[2]',
      icon: "link",
      iconColor: "accent",
      fields: [
        { label: t.t("links.field.address", "Address"), value: "=data.link.url", copyable: true, ...(https ? { onTap: act.open("=data.link.url") } : {}) },
        { label: t.t("links.field.list", "List"), value: where === "shared" ? t.t("links.shared.title", "Shared with everyone") : t.t("links.mine.title", "Just yours") },
        { label: t.t("links.field.added_by", "Added by"), value: "=data.link.addedBy" },
        { label: t.t("links.field.added", "Added"), value: '=if(data.link.addedAt == null, "", formatDate(data.link.addedAt, "date"))' },
      ],
      children: [
        ...(https ? [section([button(t.t("links.open", "Open"), act.open("=data.link.url"), { style: "primary", icon: "external" })])] : []),
        ...(canChange
          ? [
              section([
                button(t.t("links.remove", "Remove"), act.confirm({
                  title: t.t("links.remove.confirm", "Remove this link?"),
                  message: link.title,
                  confirm: t.t("links.remove", "Remove"),
                  role: "destructive",
                  then: act.http({ method: "DELETE", path, then: [act.haptic("success"), act.back()] }),
                }), { style: "destructive", icon: "trash" }),
              ]),
            ]
          : []),
      ],
    }),
  });
}

/** The form for a new link (`existing` absent: it lands in "mine", or "shared" for an editor who picks it) or an edit of one. */
export function linkForm(t: Translator, v: Viewer, existing?: { where: Where; link: Link }): ScreenDocument {
  const fail = act.toast(`=coalesce(result.body.error, ${lit(t.t("links.save.failed", "Couldn't save the link."))})`, "error");
  const fields = [
    field({ kind: "text", name: "title", label: t.t("links.form.title", "Title"), value: existing?.link.title, required: true, maxLength: 200, autofocus: true }),
    field({ kind: "url", name: "url", label: t.t("links.form.address", "Address"), placeholder: "https://…", value: existing?.link.url, required: true, maxLength: 2000 }),
  ];
  const picker = !existing && v.canEdit
    ? [
        section([
          field({
            kind: "picker",
            name: "list",
            label: t.t("links.form.list", "List"),
            pickerStyle: "segmented",
            value: "mine",
            options: [{ value: "mine", label: t.t("links.mine.short", "Just me") }, { value: "shared", label: t.t("links.shared.short", "Everyone") }],
          }),
        ]),
      ]
    : [];
  return screen({
    title: existing ? t.t("links.edit.title", "Edit link") : t.t("links.add", "Add a link"),
    body: form("link", [section(fields), ...picker], {
      submit: {
        label: existing ? t.t("links.save", "Save") : t.t("links.form.add", "Add"),
        action: act.http({
          method: existing ? "PATCH" : "POST",
          path: existing ? `/api/links/${existing.where}/${existing.link.id}` : v.canEdit ? "='/api/links/' + form.list" : "/api/links/mine",
          body: { title: "=trim(form.title)", url: "=trim(form.url)" },
          then: [act.haptic("success"), act.back()],
          catch: fail,
        }),
      },
    }),
  });
}
