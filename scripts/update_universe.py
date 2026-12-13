"""Regenerates data/universe.tsv (k-space systems, stargates and skyhook planets).

    python scripts/update_universe.py

Systems and gates come from the SDE CSV dump published by Fuzzwork; the planets' skyhook
reagents from CCP's own JSONL SDE (planetResources and mapPlanets), which Fuzzwork doesn't carry.

Output format (tabs):
    S  <system_id>  <name>  <region>  <security>
    J  <from_id>  <to_id>          (once per gate pair, from < to)
    P  <planet_id>  <system_id>  <celestial_index>  <reagent_type_id>  <units_per_hour>  <surplus_capacity>
                                   (planets whose skyhook harvests a reagent: lava and ice)
Only k-space (ids 30000000-30999999) is kept: wormholes have no gates.
"""
import csv
import io
import json
import pathlib
import urllib.request
import zipfile

BASE = "https://www.fuzzwork.co.uk/dump/latest/csv/"
CCP_SDE = "https://developers.eveonline.com/static-data/eve-online-static-data-latest-jsonl.zip"
OUT = pathlib.Path(__file__).resolve().parent.parent / "data" / "universe.tsv"


def fetch(url, timeout=60):
    req = urllib.request.Request(url, headers={"User-Agent": "eve-scouting"})
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return r.read()


def rows(name):
    text = fetch(BASE + name + ".csv").decode("utf-8-sig")
    return list(csv.DictReader(io.StringIO(text)))


def kspace(i):
    return 30000000 <= int(i) < 31000000


def jsonl(z, name):
    with z.open(name) as f:
        for line in f:
            if line.strip():
                yield json.loads(line)


def skyhook_planets(systems):
    """(planet_id, system_id, celestial_index, reagent, units/hour, surplus capacity) for every
    planet in `systems` whose skyhook harvests a reagent."""
    z = zipfile.ZipFile(io.BytesIO(fetch(CCP_SDE, timeout=300)))
    reagents = {}
    for r in jsonl(z, "planetResources.jsonl"):
        g = r.get("reagent")
        if g and g.get("amount_per_cycle"):
            per_hour = round(g["amount_per_cycle"] * 3600 / (g.get("cycle_period") or 3600))
            reagents[r["_key"]] = (g["type_id"], per_hour, g.get("unsecured_capacity", 0))
    out = []
    for p in jsonl(z, "mapPlanets.jsonl"):
        r = reagents.get(p["_key"])
        if r and p["solarSystemID"] in systems:
            out.append((p["_key"], p["solarSystemID"], p.get("celestialIndex", 0), *r))
    return sorted(out)


def main():
    regions = {r["regionID"]: r["regionName"] for r in rows("mapRegions")}
    lines = []
    systems = set()
    for s in rows("mapSolarSystems"):
        if kspace(s["solarSystemID"]):
            sec = float(s["security"] or 0)
            systems.add(int(s["solarSystemID"]))
            lines.append(f"S\t{s['solarSystemID']}\t{s['solarSystemName']}\t{regions.get(s['regionID'], '?')}\t{sec:.4f}")
    pairs = set()
    for j in rows("mapSolarSystemJumps"):
        a, b = int(j["fromSolarSystemID"]), int(j["toSolarSystemID"])
        if kspace(a) and kspace(b):
            pairs.add((min(a, b), max(a, b)))
    lines += [f"J\t{a}\t{b}" for a, b in sorted(pairs)]
    planets = skyhook_planets(systems)
    lines += ["P\t" + "\t".join(map(str, p)) for p in planets]
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
    print(f"{OUT}: {len(systems)} systems, {len(pairs)} gates, {len(planets)} skyhook planets")


if __name__ == "__main__":
    main()
