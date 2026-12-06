#!/usr/bin/env python3
"""Serbian Latin -> Cyrillic for id<TAB>text lines (stdin -> stdout); ICU syntax, placeholders, kept names and English-looking words stay as they are. A translator sometimes answers sr in Latin letters; OwnWing writes Serbian in Cyrillic, as Nextcloud does."""
import os, re, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import i18n  # noqa: E402
# the glossary's kept names (tools/i18n/glossary.tsv, each extension's .agents/glossary.tsv and name), longest first
KEEP = i18n.Data().glossary.keep
DI = {"lj": "љ", "Lj": "Љ", "LJ": "Љ", "nj": "њ", "Nj": "Њ", "NJ": "Њ", "dž": "џ", "Dž": "Џ", "DŽ": "Џ"}
MONO = dict(zip("abcčćdđefghijklmnoprsštuvzžABCČĆDĐEFGHIJKLMNOPRSŠTUVZŽ",
                "абцчћдђефгхијклмнопрсштувзжАБЦЧЋДЂЕФГХИЈКЛМНОПРСШТУВЗЖ"))
def conv(s):
    out, i = [], 0
    while i < len(s):
        two = s[i:i+2]
        if two in DI: out.append(DI[two]); i += 2; continue
        out.append(MONO.get(s[i], s[i])); i += 1
    return "".join(out)
# protected: kept names, ICU heads "{name" / "{n, plural," / selector words before "{", =N, words with a digit or internal capital (URLs, iOS, macOS)
PROT = re.compile("|".join(re.escape(k) for k in KEEP) +
    r"|\{\s*\w+\s*(?:,\s*\w+\s*,?)?|\b(?:zero|one|two|few|many|other|=\d+)\s*(?=\{)|\b\w*\d\w*\b|\b[a-z]+[A-Z]\w*\b|https?://\S+|\b[A-Z]{2,}\b|\b\w*[wyqxWYQX]\w*\b")
def line(t):
    out, last = [], 0
    for m in PROT.finditer(t):
        out.append(conv(t[last:m.start()])); out.append(m.group(0)); last = m.end()
    out.append(conv(t[last:]))
    return "".join(out)
for raw in sys.stdin:
    raw = raw.rstrip("\n")
    if "\t" not in raw: print(raw); continue
    i, t = raw.split("\t", 1)
    print(i + "\t" + line(t))
