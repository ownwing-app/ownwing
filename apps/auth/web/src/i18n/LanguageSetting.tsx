import { call } from "../api";
import type { PaneProps } from "../Settings";
import { Chip, Group, NavBar, Row } from "../ui";
import { LOCALES, setLocale, speaks, t, tr, type LocaleInfo } from ".";
import { speaksTags, unspoken, type Speaks } from "./runtime";

/** The person's choice, as its own name: "Français", or "Automatic". */
function chosen(tag: string | null | undefined) {
  return LOCALES.find((l) => l.bcp47 === tag)?.name ?? t("general.language.automatic", "Automatic");
}

/** Settings › General › Language: one language for every app. OwnWing keeps it (tokens carry it
 * as the `locale` claim, a `prefs` event tells the apps); Automatic = each browser's and phone's own. */
export function LanguageGroup({ me }: Pick<PaneProps, "me">) {
  return (
    <Group head={t("general.language", "Language")} foot={t("general.language.detail", "For every app. Automatic follows each browser and phone.")}>
      <Row icon={<Chip glyph="globe" color="blue" />} title={t("general.language", "Language")} value={chosen(me.locale)} href="/general/language" />
    </Group>
  );
}

/** Which apps have each language, for the list: OwnWing itself and every app that says what it speaks. The
 * phones' lists follow the same rule (Swift `LanguageCoverage`, Kotlin `LanguageRules.coverage`). A language no app has
 * isn't offered, but the one already chosen stays in the list. */
export function offered(apps: { name: string; speaks: Speaks }[], chosen: string | null | undefined): { language: LocaleInfo; has: string[]; lacks: string[] }[] {
  return LOCALES.map((language) => {
    const lacks = apps.filter((a) => unspoken(language.bcp47, a.speaks)).map((a) => a.name);
    return { language, lacks, has: apps.map((a) => a.name).filter((n) => !lacks.includes(n)) };
  }).filter(({ language, has }) => language.code === "en" || language.bcp47 === chosen || (has.length > 0 && apps.some((a) => a.speaks(language.code))));
}

/** The line under a language: which apps have it, or the few that don't. */
function where({ has, lacks }: { has: string[]; lacks: string[] }) {
  if (!lacks.length) return t("general.language.every", "In every app");
  if (!has.length) return t("general.language.none", "In no app yet: they show English");
  return lacks.length <= has.length
    ? t("general.language.but", "In every app but {apps}", { apps: tr().list(lacks) })
    : t("general.language.only", "Only in {apps}", { apps: tr().list(has) });
}

/** The list: Automatic first, then the languages the apps have, each by its own name and in its own
 * direction, with which apps have it. */
export function LanguagePage({ me, reload }: PaneProps) {
  const current = me.locale ?? "";
  const apps = [{ name: "OwnWing", speaks: speaks as Speaks }, ...(me.apps ?? []).filter((a) => a.languages).map((a) => ({ name: a.name, speaks: speaksTags(a.languages) }))];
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
      <Group foot={t("general.language.more", "An app that doesn’t have your language shows English and says so. More languages can be added to OwnWing.")}>
        {offered(apps, me.locale).map(({ language: l, ...apps }) => (
          <Row key={l.code} title={<span lang={l.bcp47} dir={l.dir}>{l.name}</span>} sub={where(apps)} onClick={() => void choose(l.bcp47)} check={current === l.bcp47} />
        ))}
      </Group>
    </>
  );
}
