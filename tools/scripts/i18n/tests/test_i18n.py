"""The pipeline's own tests: python3 -m unittest discover -s tools/scripts/i18n/tests (the `i18n` checks area)."""
import contextlib, io, json, os, sys, tempfile, types, unittest

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
import i18n  # noqa: E402

DATA = i18n.Data()
CASES = i18n.load_json(os.path.join(i18n.I18N, "tests", "icu.json"))


class ICU(unittest.TestCase):
    def test_shared_cases_parse_with_their_placeholders(self):
        for c in CASES["format"]:
            self.assertEqual(sorted(i18n.icu_facts(i18n.parse_icu(c["msg"]))["args"]), c["args"], c["msg"])

    def test_bad_messages_are_refused(self):
        for bad in CASES["bad"]:
            with self.assertRaises(i18n.ICUError, msg=bad):
                i18n.parse_icu(bad)


class Validate(unittest.TestCase):
    def v(self, code, src, tr):
        return i18n.validate(DATA, code, src, tr)

    def test_a_good_translation_passes(self):
        self.assertEqual(self.v("fr", "Sign out {name}", "Se déconnecter ({name})"), [])
        self.assertEqual(self.v("zh_CN", "{n, plural, one {# link} other {# links}}", "{n, plural, other {# 个链接}}"), [])

    def test_placeholders_must_match(self):
        self.assertIn("missing {name}", self.v("fr", "Sign out {name}", "Se déconnecter"))
        self.assertIn("{nom} is not in the English", self.v("fr", "Sign out {name}", "Se déconnecter {name} {nom}"))

    def test_plural_forms_follow_cldr(self):
        src = "{n, plural, one {# link} other {# links}}"
        self.assertTrue(any("has no plural form one" in e for e in self.v("zh_CN", src, "{n, plural, one {#} other {# 个链接}}")))
        self.assertTrue(any("needs the plural forms zero one two few many other" in e for e in self.v("ar", src, "{n, plural, one {رابط} other {# روابط}}")))
        self.assertTrue(any("is a plural in the English" in e for e in self.v("fr", src, "{n} liens")))
        # French needs one and other only (its "many" is for millions)
        self.assertEqual(self.v("fr", src, "{n, plural, one {# lien} other {# liens}}"), [])

    def test_glossary_terms_and_scripts(self):
        self.assertIn('keep "OwnWing" as written', self.v("fr", "Sign in to OwnWing", "Connexion à Ownwing"))
        self.assertIn("not translated: no arabic letters", self.v("ar", "Nothing shared yet.", "Nothing shared yet."))
        self.assertEqual(self.v("ar", "OwnWing", "OwnWing"), [], "only kept terms: nothing to translate")
        # an app name that only opens a sentence may be the plain word; mid-sentence it is the app
        self.assertEqual(self.v("fr", "Photos and videos", "Photos et vidéos"), [])
        self.assertEqual(self.v("fr", "Files in the trash", "Fichiers dans la corbeille"), [])
        self.assertIn('keep "Photos" as written', self.v("fr", "Open Photos", "Ouvrir Images"))
        self.assertIn('keep "OwnWing" as written', self.v("fr", "OwnWing is ready", "Ownwing est prêt"))
        self.assertIn("a word mixes Latin and cyrillic letters", self.v("ru", "Files", "Файлs"))
        self.assertEqual(self.v("ru", "Open Photos", "Открыть Photos"), [])
        self.assertEqual(self.v("ar", "Like Finder and Google Drive", "مثل Finder وGoogle Drive"), [])
        self.assertEqual(self.v("cs", "the iPhone passcode", "kód na iPhonu"), [])
        self.assertIn('keep "iPhone" as written', self.v("cs", "the iPhone passcode", "kód na telefonu"))
        self.assertEqual(self.v("ja", "{used} of {total}", "{used} / {total}"), [])
        self.assertIn("not translated: no cjk letters", self.v("ja", "Nothing shared yet.", "Nothing shared now."))
        # a short name or unit kept exactly as written is fine; a lowercase word left in English is not
        self.assertEqual(self.v("ru", "{fps} fps", "{fps} fps"), [])
        self.assertEqual(self.v("ru", "CPU", "CPU"), [])
        self.assertIn("not translated: no cyrillic letters", self.v("ru", "Page down", "Page down"))
        self.assertIn("right-to-left marks in a left-to-right language", self.v("fr", "Add", "‏Ajouter"))
        self.assertIn("unbalanced bidi isolates", self.v("ar", "Add", "⁨إضافة"))

    def test_length_and_lines(self):
        self.assertTrue(any("too long" in e for e in self.v("fr", "Add", "x" * 200)))
        self.assertIn("line breaks differ from the English", self.v("fr", "One line", "Une\nligne"))


class Derive(unittest.TestCase):
    def test_british_spelling(self):
        self.assertEqual(i18n.uk_spelling("Organize your favorite colors"), "Organise your favourite colours")
        self.assertEqual(i18n.uk_spelling("Canceled. The program stays."), "Cancelled. The program stays.")

    def test_formal_german_and_mexican_spanish_markers(self):
        self.assertTrue(i18n.INFORMAL_DE.search("Melde dich an"))
        self.assertFalse(i18n.INFORMAL_DE.search("Abmelden"))
        self.assertTrue(i18n.SPAIN_ES.search("Guardad los ficheros"))
        self.assertTrue(i18n.SPAIN_ES.search("¿Podéis entrar?"))
        self.assertFalse(i18n.SPAIN_ES.search("Cerrar sesión"))


class Extract(unittest.TestCase):
    def scan_text(self, text):
        import tempfile
        d = tempfile.mkdtemp()
        with open(os.path.join(d, "a.tsx"), "w") as f:
            f.write(text)
        return i18n.scan({"id": "x", "code": [d]})

    def test_calls_with_english_and_notes(self):
        found, errs = self.scan_text('t("a.b", "Hello {name}", { name })\ntr.t(\'a.c\', "It\\\'s", )\nt("a.d", `Open` /* verb */)\n// t("a.e", "an example")\n')
        self.assertEqual(errs, [])
        self.assertEqual({k: v[:2] for k, v in found.items()}, {"a.b": ("Hello {name}", None), "a.c": ("It's", None), "a.d": ("Open", "verb")})

    def test_mistakes_are_reported(self):
        _, errs = self.scan_text('t("a.b", label)\nt("a.c", "One")\nt("a.c", "Two")\n')
        self.assertEqual(len(errs), 2, errs)

    def test_hash_is_stable_and_note_sensitive(self):
        self.assertEqual(i18n.hash_of("Add", None), i18n.hash_of("Add", None))
        self.assertNotEqual(i18n.hash_of("Open", None), i18n.hash_of("Open", "verb"))
        self.assertRegex(i18n.hash_of("Add", None), r"^[a-z2-7]{8}$")


class Extensions(unittest.TestCase):
    """An extension brings its own catalogs (.agents/i18n.json) and kept terms (.agents/glossary.tsv)."""

    def repo(self, ext_apps, glossary=None, core_apps=()):
        import tempfile
        root = tempfile.mkdtemp()
        os.makedirs(os.path.join(root, "tools", "i18n"))
        with open(os.path.join(root, "tools", "i18n", "apps.json"), "w") as f:
            json.dump({"apps": list(core_apps)}, f)
        with open(os.path.join(root, "tools", "i18n", "glossary.tsv"), "w") as f:
            f.write("# term\tlocale\ttranslation\nOwnWing\t*\t\n@style\tfr\tvous\n")
        ext = os.path.join(root, "extensions", "notes")
        os.makedirs(os.path.join(ext, ".agents"))
        with open(os.path.join(ext, "ownwing-extension.json"), "w") as f:
            json.dump({"id": "notes", "name": "Notes"}, f)
        with open(os.path.join(ext, ".agents", "i18n.json"), "w") as f:
            json.dump({"apps": ext_apps}, f)
        if glossary is not None:
            with open(os.path.join(ext, ".agents", "glossary.tsv"), "w") as f:
                f.write(glossary)
        os.makedirs(os.path.join(root, "extensions", "bare"))  # an extension with nothing to translate
        return root

    def test_paths_are_from_the_extension_folder(self):
        root = self.repo([{"id": "notes", "name": "Notes", "catalog": "web/src/locales", "code": ["web/src", "server/src"],
                           "runtime": "server/src/i18n.rs", "notice": "web/src/i18n/LanguageNotice.tsx"}], core_apps=[{"id": "id", "catalog": "apps/auth/web/src/locales", "code": ["apps/auth/web/src"]}])
        apps = i18n.load_apps(root)
        self.assertEqual([a["id"] for a in apps], ["id", "notes"])
        self.assertEqual(apps[1]["catalog"], "extensions/notes/web/src/locales")
        self.assertEqual(apps[1]["code"], ["extensions/notes/web/src", "extensions/notes/server/src"])
        self.assertEqual(apps[1]["runtime"], "extensions/notes/server/src/i18n.rs")
        self.assertEqual(apps[1]["notice"], "extensions/notes/web/src/i18n/LanguageNotice.tsx")

    def test_an_app_id_is_unique_and_paths_stay_inside(self):
        dup = self.repo([{"id": "id", "catalog": "src/locales", "code": ["src"]}],
                        core_apps=[{"id": "id", "catalog": "apps/auth/web/src/locales", "code": ["apps/auth/web/src"]}])
        with self.assertRaises(SystemExit):
            i18n.load_apps(dup)
        with self.assertRaises(SystemExit):
            i18n.load_apps(self.repo([{"id": "notes", "catalog": "../other/locales", "code": ["src"]}]))
        with self.assertRaises(SystemExit):
            i18n.load_apps(self.repo([{"id": "notes", "catalog": "src/locales"}]))

    def test_kept_terms_come_from_its_glossary_and_its_name(self):
        root = self.repo([], glossary="Markdown\t*\t\nnote\tfr\tnote\n")
        g = i18n.load_glossaries(root, DATA.locales)
        self.assertEqual(set(g.keep), {"OwnWing", "Markdown", "Notes"})
        self.assertEqual(g.fixed["fr"], {"note": "note"})
        self.assertEqual(g.style, {"fr": "vous"})
        with self.assertRaises(SystemExit):  # how to address the reader is OwnWing's, not an extension's
            i18n.load_glossaries(self.repo([], glossary="@style\tfr\ttu\n"), DATA.locales)

    def test_the_repo_glossary_names_no_extension(self):
        core = i18n.load_glossary(os.path.join(i18n.I18N, "glossary.tsv"), DATA.locales)
        for _, manifest in i18n.extensions(i18n.REPO):
            if manifest.get("name"):
                self.assertNotIn(manifest["name"], core.keep, "an extension's name is kept from its manifest")
                self.assertIn(manifest["name"], DATA.glossary.keep)


class Locales(unittest.TestCase):
    def test_nextclouds_53_plus_english(self):
        self.assertEqual(len(DATA.locales), 54)
        self.assertEqual({c for c, l in DATA.locales.items() if l["dir"] == "rtl"}, {"ar", "fa", "ug"})
        self.assertEqual(DATA.chain("zh_HK"), ["zh_HK", "zh_TW"])
        self.assertEqual(DATA.chain("de_DE"), ["de_DE", "de"])
        self.assertEqual(set(DATA.children("de")), {"de_DE"})

class Memories(unittest.TestCase):
    """An extension keeps every translation its apps use, and its own wording wins for them."""

    def test_an_extensions_own_wording_is_kept_and_wins_for_its_apps(self):
        with tempfile.TemporaryDirectory() as d:
            path = lambda code, home=None: os.path.join(d, home or "core", f"{code}.tsv")
            for home in ("core", "dash"):
                os.makedirs(os.path.join(d, home))
            # "Up": a key to the core, a running service to the extension; both use the same English
            def put(p, text):
                with open(p, "w", encoding="utf-8") as f:
                    f.write(text)

            def get(p):
                with open(p, encoding="utf-8") as f:
                    return f.read()

            put(path("fr"), "aaaaaaaa\tMonter\n")
            put(path("fr", "dash"), "aaaaaaaa\tEn service\n")
            data = types.SimpleNamespace(apps=[{"id": "files"}, {"id": "sample-notes", "home": "dash"}])
            data._homes = {"aaaaaaaa": [None, "dash"], "bbbbbbbb": [None, "dash"]}
            old, i18n.tm_path = i18n.tm_path, path
            try:
                tm = i18n.read_tm(data, "fr")
                self.assertEqual(tm["aaaaaaaa"], "Monter")  # the core's, for the core's apps
                self.assertEqual(i18n.own_view(data, {"fr": tm}, "dash")["fr"].get("aaaaaaaa"), "En service")
                tm["bbbbbbbb"] = "Envoyer"  # a new translation, which both use
                i18n.write_tm(data, "fr", tm)
                self.assertEqual(get(path("fr")), "aaaaaaaa\tMonter\nbbbbbbbb\tEnvoyer\n")
                self.assertEqual(get(path("fr", "dash")), "aaaaaaaa\tEn service\nbbbbbbbb\tEnvoyer\n")
            finally:
                i18n.tm_path = old


class Languages(unittest.TestCase):
    """Decision 0024: English is the only language a build needs; another one is asked for, an app speaks it from 80%."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.root = self.dir.name
        self.old = (i18n.REPO, i18n.I18N, i18n.EMBEDS)
        i18n.REPO, i18n.I18N = self.root, os.path.join(self.root, "tools", "i18n")
        i18n.EMBEDS = [(i18n.CANON_RUNTIME, "ts")]
        for path in (i18n.CANON_RUNTIME, "tools/i18n/locales.json", "tools/i18n/glossary.tsv"):
            self.put(path, open(os.path.join(self.old[0], path), encoding="utf-8").read())
        self.put("tools/i18n/apps.json", json.dumps({"apps": [{"id": "web", "catalog": "web/locales", "code": ["web/src"], "speaksFor": ["files"]}]}))
        self.strings = ["One", "Two", "Three", "Four", "Hello {name}"]
        self.put("web/src/a.ts", "".join(f't("a.s{n}", "{s}");\n' for n, s in enumerate(self.strings)))
        ext = {"apps": [{"id": "notes", "catalog": "src/locales", "code": ["src"]}]}
        self.put("extensions/notes/.agents/i18n.json", json.dumps(ext))
        self.put("extensions/notes/ownwing-extension.json", '{\n  "id": "notes",\n  "version": "1.0.0",\n  "name": "Notes"\n}\n')
        self.put("extensions/notes/src/b.ts", 't("b.note", "A note");\nt("b.one", "One");\n')
        self.assertEqual(self.run_i18n("extract"), 0)

    def tearDown(self):
        i18n.REPO, i18n.I18N, i18n.EMBEDS = self.old
        self.dir.cleanup()

    def put(self, path, text):
        full = os.path.join(self.root, path)
        os.makedirs(os.path.dirname(full), exist_ok=True)
        with open(full, "w", encoding="utf-8") as f:
            f.write(text)

    def has(self, path):
        return os.path.exists(os.path.join(self.root, path))

    def json(self, path):
        with open(os.path.join(self.root, path), encoding="utf-8") as f:
            return json.load(f)

    def run_i18n(self, *args, stdin=""):
        out, inp = io.StringIO(), sys.stdin
        sys.stdin = io.StringIO(stdin)
        try:
            with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
                return i18n.main(list(args))
        finally:
            sys.stdin = inp
            self.said = out.getvalue()

    def french(self, *strings):
        return "".join(f"{i18n.hash_of(s, None)}\t{s} (fr)\n" for s in strings)

    def test_english_alone_passes(self):
        self.assertEqual(self.run_i18n("check"), 0, self.said)
        self.assertEqual(self.json(i18n.SPEAKS_TABLE), {"files": []})

    def test_an_app_speaks_a_language_from_80_percent_and_a_missing_string_never_fails(self):
        self.assertEqual(self.run_i18n("apply", "fr", "--app", "web", stdin=self.french("One", "Two", "Three")), 0, self.said)
        self.assertFalse(self.has("web/locales/fr.json"), "3 of 5: the app stays in English, whole")
        self.assertEqual(self.run_i18n("check"), 0, self.said)
        self.assertEqual(self.run_i18n("apply", "fr", "--app", "web", stdin=self.french("Four")), 0, self.said)
        self.assertEqual(self.json("web/locales/fr.json")["a.s0"], "One (fr)")
        self.assertEqual(self.json(i18n.SPEAKS_TABLE), {"files": ["fr"]})
        self.assertEqual(self.run_i18n("check"), 0, "one string is still missing: " + self.said)
        # asked for in one app only: the extension gets no memory and no language
        self.assertFalse(self.has("extensions/notes/.agents/tm/fr.tsv"))
        self.assertNotIn("languages", self.json("extensions/notes/ownwing-extension.json"))

    def test_an_extensions_manifest_says_what_it_speaks(self):
        self.assertEqual(self.run_i18n("apply", "pt_BR", "--app", "notes", stdin=self.french("One", "A note")), 0, self.said)
        manifest = self.json("extensions/notes/ownwing-extension.json")
        self.assertEqual(manifest["languages"], ["pt-BR"])
        self.assertEqual(list(manifest), ["id", "version", "languages", "name"])
        self.assertFalse(self.has("tools/i18n/tm/pt_BR.tsv"), "the core wasn't asked for it")
        self.assertEqual(self.run_i18n("check"), 0, self.said)

    def test_check_still_fails_on_what_is_wrong(self):
        self.run_i18n("apply", "fr", stdin=self.french("One", "Two", "Three", "Four"))
        h = i18n.hash_of("Hello {name}", None)
        self.assertEqual(self.run_i18n("apply", "fr", stdin=f"{h}\tBonjour {{nom}}\n"), 1, "a broken placeholder is refused")
        with open(os.path.join(self.root, "tools/i18n/tm/fr.tsv"), "a", encoding="utf-8") as f:
            f.write(f"{h}\tBonjour {{nom}}\n")
        self.assertEqual(self.run_i18n("check"), 1)
        self.assertIn(h, self.said)

    def test_check_fails_when_en_json_is_behind_the_code(self):
        self.put("web/src/a.ts", 't("a.new", "New");\n')
        self.assertEqual(self.run_i18n("check"), 1)
        self.assertIn("run tools/scripts/i18n/i18n extract", self.said)

    def test_drop_removes_a_language_from_the_core_and_leaves_an_extensions(self):
        self.run_i18n("apply", "fr", stdin=self.french("One", "Two", "Three", "Four", "A note"))
        self.assertTrue(self.has("web/locales/fr.json") and self.has("extensions/notes/src/locales/fr.json"))
        self.assertEqual(self.run_i18n("drop", "fr"), 0, self.said)
        self.assertFalse(self.has("web/locales/fr.json") or self.has("tools/i18n/tm/fr.tsv"))
        self.assertTrue(self.has("extensions/notes/.agents/tm/fr.tsv") and self.has("extensions/notes/src/locales/fr.json"))
        self.assertEqual(self.run_i18n("check"), 0, self.said)



if __name__ == "__main__":
    unittest.main()

