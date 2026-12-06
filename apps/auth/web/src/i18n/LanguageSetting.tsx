import { call } from "../api";
import type { PaneProps } from "../Settings";
import { Chip, Group, NavBar, Row } from "../ui";
import { LOCALES, setLocale, t } from ".";

/** The person's choice, as its own name: "Français", or "Automatic". */
function chosen(tag: string | null | undefined) {
  return LOCALES.find((l) => l.bcp47 === tag)?.name ?? t("general.language.automatic", "Automatic");
}

/** Settings › General › Language: one language for every app. OwnWing ID keeps it (tokens carry it
 * as the `locale` claim, a `prefs` event tells the apps); Automatic = each browser's and phone's own. */
export function LanguageGroup({ me }: Pick<PaneProps, "me">) {
  return (
    <Group head={t("general.language", "Language")} foot={t("general.language.detail", "For every app. Automatic follows each browser and phone.")}>
      <Row icon={<Chip glyph="globe" color="blue" />} title={t("general.language", "Language")} value={chosen(me.locale)} href="/general/language" />
    </Group>
  );
}

/** The list: Automatic first, then every language by its own name, each written in its own direction. */
export function LanguagePage({ me, reload }: PaneProps) {
  const current = me.locale ?? "";
  async function choose(tag: string) {
    if (tag === current) return;
    // saved first, so the page drawn again in the new language reads the new choice
    const r = await call("PUT", "/api/prefs", { locale: tag });
    if (!r.ok) return;
    await reload();
    await setLocale(tag || null);
  }
  return (
    <>
      <NavBar back={{ href: "/general", label: t("general.title", "General") }} title={t("general.language", "Language")} />
      <Group foot={t("general.language.detail", "For every app. Automatic follows each browser and phone.")}>
        <Row title={t("general.language.automatic", "Automatic")} onClick={() => void choose("")} check={current === ""} />
      </Group>
      <Group>
        {LOCALES.map((l) => (
          <Row key={l.code} title={<span lang={l.bcp47} dir={l.dir}>{l.name}</span>} onClick={() => void choose(l.bcp47)} check={current === l.bcp47} />
        ))}
      </Group>
    </>
  );
}
