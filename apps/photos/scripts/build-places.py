#!/usr/bin/env python3
"""Build the offline reverse-geocoding table for Photos from GeoNames (CC BY 4.0).
Output: <models>/geo/places.tsv (PHOTOS_MODELS) with
geonameid, lat, lon, name, name_fr, name_ar, admin1, country, population  (cities with population >= 500).
"""
import csv, io, os, sys, urllib.request, zipfile
OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.environ.get("PHOTOS_MODELS", "models"), "geo")
BASE = "https://download.geonames.org/export/dump/"
os.makedirs(OUT, exist_ok=True)

def fetch(name):
    path = os.path.join(OUT, name)
    if not os.path.exists(path):
        print("downloading", name, flush=True)
        urllib.request.urlretrieve(BASE + name, path + ".tmp")
        os.rename(path + ".tmp", path)
    return path

cities = {}
with zipfile.ZipFile(fetch("cities500.zip")) as z:
    for row in csv.reader(io.TextIOWrapper(z.open("cities500.txt"), "utf-8"), delimiter="\t", quoting=csv.QUOTE_NONE):
        cities[row[0]] = {"lat": row[4], "lon": row[5], "name": row[1], "cc": row[8], "a1": row[10], "pop": row[14]}
admin1 = {}
for row in csv.reader(open(fetch("admin1CodesASCII.txt"), encoding="utf-8"), delimiter="\t", quoting=csv.QUOTE_NONE):
    admin1[row[0]] = (row[1], row[3])  # name, geonameid
countries = {}
for line in open(fetch("countryInfo.txt"), encoding="utf-8"):
    if line.startswith("#"):
        continue
    f = line.rstrip("\n").split("\t")
    countries[f[0]] = (f[4], f[16])  # name, geonameid
want = set(cities) | {g for _, g in admin1.values()} | {g for _, g in countries.values()}
alt = {}  # (geonameid, lang) -> name (preferred names win)
with zipfile.ZipFile(fetch("alternateNamesV2.zip")) as z:
    for row in csv.reader(io.TextIOWrapper(z.open("alternateNamesV2.txt"), "utf-8"), delimiter="\t", quoting=csv.QUOTE_NONE):
        gid, lang, name, preferred = row[1], row[2], row[3], row[4] == "1"
        if lang in ("fr", "ar", "en") and gid in want and (preferred or (gid, lang) not in alt):
            if len(row) > 7 and (row[6] == "1" or row[7] == "1"):  # colloquial / historic
                continue
            alt[(gid, lang)] = name
with open(os.path.join(OUT, "places.tsv"), "w", encoding="utf-8") as out:
    for gid, c in cities.items():
        a1name, a1gid = admin1.get(f"{c['cc']}.{c['a1']}", ("", ""))
        cname, cgid = countries.get(c["cc"], (c["cc"], ""))
        def tr(g, lang, default):
            return alt.get((g, lang), default)
        admin = " / ".join(dict.fromkeys(x for x in (tr(a1gid, "en", a1name), tr(a1gid, "fr", a1name), tr(a1gid, "ar", "")) if x))
        country = " / ".join(dict.fromkeys(x for x in (tr(cgid, "en", cname), tr(cgid, "fr", cname), tr(cgid, "ar", "")) if x))
        out.write("\t".join([gid, c["lat"], c["lon"], c["name"], tr(gid, "fr", ""), tr(gid, "ar", ""), admin, country, c["pop"] or "0"]) + "\n")
print("places:", len(cities))
