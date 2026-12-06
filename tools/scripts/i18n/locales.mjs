#!/usr/bin/env node
// Refreshes the CLDR plural data in tools/i18n/locales.json from this Node's Intl (full ICU), and keeps
// the rest of each entry as written. Run it after adding a language (ownwing-i18n skill):
//   node tools/scripts/i18n/locales.mjs
// plural       every cardinal category the locale has (what a translation may use)
// pluralNeeds  the categories whole numbers 0…100000 actually reach (what a translation must have:
//              fr's "many" only exists for 1 000 000, so French needs one and other)
// ordinal      the ordinal categories ({n, selectordinal, …})
// It also writes tools/i18n/plurals.test.json: the category of sample numbers per locale, which the Rust
// loader's own plural rules are tested against (packages/sdk/rust/tests/i18n.rs).
import { readFileSync, writeFileSync } from "node:fs";

const root = new URL("../../../", import.meta.url);
const file = new URL("tools/i18n/locales.json", root);
const data = JSON.parse(readFileSync(file, "utf8"));
const ORDER = ["zero", "one", "two", "few", "many", "other"];
const byOrder = (a, b) => ORDER.indexOf(a) - ORDER.indexOf(b);
const SAMPLES = [...Array(230).keys(), 1000, 1001, 1002, 1011, 1100, 10000, 100000, 1000000, 2000000];

const tests = {};
for (const l of data.locales) {
  const card = new Intl.PluralRules(l.bcp47, { type: "cardinal" });
  const ord = new Intl.PluralRules(l.bcp47, { type: "ordinal" });
  const needs = new Set();
  for (let n = 0; n <= 100000; n++) needs.add(card.select(n));
  l.plural = [...card.resolvedOptions().pluralCategories].sort(byOrder);
  l.pluralNeeds = [...needs].sort(byOrder);
  l.ordinal = [...ord.resolvedOptions().pluralCategories].sort(byOrder);
  tests[l.code] = Object.fromEntries(SAMPLES.map((n) => [n, card.select(n)]));
}
writeFileSync(file, JSON.stringify(data, null, 2) + "\n");
writeFileSync(new URL("tools/i18n/plurals.test.json", root), JSON.stringify({ about: "CLDR cardinal categories of whole numbers, from Node's Intl (tools/scripts/i18n/locales.mjs). Tests only.", locales: tests }) + "\n");
console.log(`${data.locales.length} locales refreshed (Node ${process.version}, ICU ${process.versions.icu}, CLDR ${process.versions.cldr})`);
