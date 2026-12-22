import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { LOCALES, formatMessage, languageName, localeInfo, matchLocale, messageArgs, negotiate, parseAcceptLanguage, speaksTags, translator, unspoken } from "../src/i18n.js";

// the cases every runtime and the pipeline share (tools/i18n/tests/icu.json)
const cases = JSON.parse(readFileSync(new URL("../../../../tools/i18n/tests/icu.json", import.meta.url), "utf8")) as {
  format: { msg: string; locale: string; vars: Record<string, unknown>; out: string; args: string[] }[];
  bad: string[];
};
const locales = JSON.parse(readFileSync(new URL("../../../../tools/i18n/locales.json", import.meta.url), "utf8")) as { locales: { code: string; bcp47: string; dir: string }[] };

describe("ICU messages", () => {
  for (const c of cases.format) {
    it(`${c.locale}: ${c.msg}`, () => {
      expect(formatMessage(c.msg, c.vars, c.locale)).toBe(c.out);
      expect(messageArgs(c.msg)).toEqual(c.args);
    });
  }
  for (const bad of cases.bad) it(`refuses ${bad}`, () => expect(() => formatMessage(bad, {}, "en")).toThrow());
});

describe("languages", () => {
  it("knows every language of tools/i18n/locales.json, English first", () => {
    expect(LOCALES.map((l) => [l.code, l.bcp47, l.dir])).toEqual(locales.locales.map((l) => [l.code, l.bcp47, l.dir]));
    expect(LOCALES[0]!.code).toBe("en");
  });

  it("matches browser tags the way Nextcloud's list means them", () => {
    const m = (t: string) => matchLocale(t);
    expect([m("fr-CA"), m("de-AT"), m("de-DE"), m("de"), m("en-US"), m("en-AU"), m("pt"), m("pt-PT"), m("es-419"), m("es-ES")]).toEqual(["fr", "de", "de_DE", "de", "en", "en_GB", "pt_BR", "pt_PT", "es_MX", "es"]);
    expect([m("zh"), m("zh-CN"), m("zh-Hans-SG"), m("zh-TW"), m("zh-Hant"), m("zh-HK"), m("zh_CN"), m("nn-NO"), m("et"), m("sr-Latn-RS")]).toEqual(["zh_CN", "zh_CN", "zh_CN", "zh_TW", "zh_TW", "zh_HK", "zh_CN", "nb", "et_EE", "sr"]);
    expect([m("tlh"), m(""), m(null), m("x-klingon")]).toEqual([null, null, null, null]);
  });

  it("negotiates the claim first, then Accept-Language, then English", () => {
    const header = parseAcceptLanguage("de-CH, fr;q=0.9, en;q=0.8, *;q=0.5");
    expect(header).toEqual(["de-CH", "fr", "en"]);
    expect(parseAcceptLanguage("en;q=0.1, ar")).toEqual(["ar", "en"]);
    expect(negotiate("zh-Hans-CN", header)).toBe("zh_CN");
    expect(negotiate(undefined, header)).toBe("de");
    expect(negotiate(null, ["tlh", "xx"])).toBe("en");
  });

  it("shows only a language the app speaks: the chosen one or English, else the browser's first", () => {
    const speaks = (c: string) => ["fr", "de", "ar"].includes(c);
    expect(negotiate("de-DE", ["fr"], speaks)).toBe("de"); // its fallback
    expect(negotiate("ja", ["fr"], speaks)).toBe("en"); // never a third language
    expect(negotiate(null, ["ja", "ar", "fr"], speaks)).toBe("ar");
    expect(negotiate(null, ["en-CA", "fr"], speaks)).toBe("en");
    expect(negotiate("en-GB", ["fr"], speaks)).toBe("en");
  });

  it("names the language the person chose and the app lacks", () => {
    const speaks = speaksTags(["fr", "zh-Hans-CN"]);
    expect(unspoken("ja", speaks)?.bcp47).toBe("ja");
    expect(unspoken("zh-CN", speaks)).toBeNull();
    expect([unspoken("en-GB", speaks), unspoken(null, speaks), unspoken("fr-CA", speaks)]).toEqual([null, null, null]);
    expect(unspoken("fr", speaksTags())?.code).toBe("fr"); // no list: English only
    expect(languageName("fr", "en")).toBe("French");
    expect(languageName("pt-BR", "en")).toBe("Brazilian Portuguese");
  });

  it("a translator: its catalog, else the English; direction and Intl", () => {
    const ar = translator("ar", { "pomodoro.signout": "تسجيل خروج {name}" });
    expect(ar.dir).toBe("rtl");
    expect(ar.lang).toBe("ar");
    // names are isolated inside right-to-left text
    expect(ar.t("pomodoro.signout", "Sign out {name}", { name: "Sam" })).toBe("تسجيل خروج ⁨Sam⁩");
    expect(ar.t("pomodoro.missing", "Back to Pomodoro")).toBe("Back to Pomodoro");
    const fr = translator("fr", { "x.broken": "{oops" });
    expect(fr.t("x.broken", "Fine {n}", { n: 2 })).toBe("Fine 2"); // a broken translation falls back to English
    expect(fr.number(1234.5)).toBe("1 234,5");
    expect(translator("en_GB").date(new Date(Date.UTC(2026, 11, 1)), { dateStyle: "short", timeZone: "UTC" })).toBe("01/12/2026");
    expect(translator("en").list(["Ana", "Sam", "Ines"])).toBe("Ana, Sam, and Ines");
    expect(localeInfo("klingon").code).toBe("en");
  });
});
