"""Build web/data/counties.json from Census inputs only (public domain; no OpenStreetMap or Overture).

Inputs, from a research run directory (default: the mounted drive's run-20261220082150):
  pep2025/co-est2025-alldata.csv        Census Vintage 2025 county population and components of change
  cenpop2020/CenPop2020_Mean_CO.txt     2020 Census county centers of population
  cenpop2020/CenPop2020_Mean_TR.txt     2020 Census tract centers of population (Connecticut only)
  bulk/tl_2023_us_county.zip            TIGER/Line 2023 counties (Connecticut planning regions only)

Vintage 2025 reports Connecticut by its nine planning regions, while the 2020 centers use the eight former
counties. Each planning region's center is the population-weighted mean of the 2020 tract centers that fall
inside its TIGER 2023 boundary, located with the atlas's own reader (scripts/us_counties.py).

Run: python3 -I tools/counties.py [RUN_DIR]
"""

import csv
import hashlib
import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent.parent
sys.path.insert(0, str(REPO / "scripts"))
import us_counties as geo  # noqa: E402  (the atlas's pinned TIGER reader)

RUN = Path(sys.argv[1]) if len(sys.argv) > 1 else Path("/Volumes/USBNVME16TB/franken_deathcare/run-20261220082150")
OUT = HERE.parent / "data" / "counties.json"
YEARS = (2021, 2022, 2023, 2024, 2025)
ABBR = {
    "01": "AL", "02": "AK", "04": "AZ", "05": "AR", "06": "CA", "08": "CO", "09": "CT", "10": "DE", "11": "DC",
    "12": "FL", "13": "GA", "15": "HI", "16": "ID", "17": "IL", "18": "IN", "19": "IA", "20": "KS", "21": "KY",
    "22": "LA", "23": "ME", "24": "MD", "25": "MA", "26": "MI", "27": "MN", "28": "MS", "29": "MO", "30": "MT",
    "31": "NE", "32": "NV", "33": "NH", "34": "NJ", "35": "NM", "36": "NY", "37": "NC", "38": "ND", "39": "OH",
    "40": "OK", "41": "OR", "42": "PA", "44": "RI", "45": "SC", "46": "SD", "47": "TN", "48": "TX", "49": "UT",
    "50": "VT", "51": "VA", "53": "WA", "54": "WV", "55": "WI", "56": "WY",
}


def require(ok, message):
    if not ok:
        raise SystemExit(f"counties: {message}")


def sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def rows(path):
    with path.open(newline="", encoding="utf-8-sig") as f:
        yield from csv.DictReader(f)


def main():
    pep = RUN / "pep2025" / "co-est2025-alldata.csv"
    centers = RUN / "cenpop2020" / "CenPop2020_Mean_CO.txt"
    tracts = RUN / "cenpop2020" / "CenPop2020_Mean_TR.txt"
    tiger = RUN / "bulk" / (geo.STEM + ".zip")
    for p in (pep, centers, tracts, tiger):
        require(p.is_file(), f"missing {p}")

    counties, nation = {}, None
    with pep.open(newline="", encoding="latin-1") as f:
        for row in csv.DictReader(f):
            state = row["STATE"]
            if row["SUMLEV"] == "040" or state not in ABBR:
                continue
            require(row["SUMLEV"] == "050", "unexpected summary level")
            code = state + row["COUNTY"]
            counties[code] = dict(
                fips=code,
                name=row["CTYNAME"],
                st=ABBR[state],
                pop=int(row["POPESTIMATE2025"]),
                deaths=[int(row[f"DEATHS{y}"]) for y in YEARS],
            )
    require(len(counties) == 3144, f"{len(counties)} counties, expected 3,144")

    where = {}
    for row in rows(centers):
        where[row["STATEFP"] + row["COUNTYFP"]] = (float(row["LATITUDE"]), float(row["LONGITUDE"]))

    # Connecticut: weight 2020 tract centers inside each 2023 planning-region boundary.
    regions = {code: geo.edges(rings) for code, _, _, rings in geo.polygons(tiger) if code.startswith("09")}
    require(sorted(regions) == sorted(c for c in counties if c.startswith("09")), "Connecticut regions differ")
    sums = {code: [0, 0.0, 0.0] for code in regions}
    for row in rows(tracts):
        if row["STATEFP"] != "09":
            continue
        pop, lat, lon = int(row["POPULATION"]), float(row["LATITUDE"]), float(row["LONGITUDE"])
        hits = [c for c, bands in regions.items() if geo.membership(bands, lon, lat) == "inside"]
        require(len(hits) == 1, f"tract {row['TRACTCE']} is in {len(hits)} planning regions")
        s = sums[hits[0]]
        s[0] += pop
        s[1] += pop * lat
        s[2] += pop * lon
    for code, (pop, lat, lon) in sums.items():
        require(pop > 0, f"{code} has no tract population")
        where[code] = (lat / pop, lon / pop)

    missing = sorted(c for c in counties if c not in where)
    require(not missing, f"no center for {missing}")
    out = []
    for code in sorted(counties):
        c = counties[code]
        lat, lon = where[code]
        out.append([code, c["name"], c["st"], round(lat, 4), round(lon, 4), c["pop"], *c["deaths"]])
    totals = [sum(r[6 + i] for r in out) for i in range(len(YEARS))]
    doc = dict(
        years=list(YEARS),
        fields=["fips", "name", "state", "lat", "lon", "pop2025", *[f"deaths{y}" for y in YEARS]],
        totals=dict(pop2025=sum(r[5] for r in out), deaths=totals),
        source=dict(
            note="U.S. Census Bureau. Vintage 2025 county estimates (resident deaths in the year to June 30); 2020 "
            "Census centers of population; TIGER/Line 2023 for Connecticut planning regions. Public domain.",
            files={p.relative_to(RUN).as_posix(): sha256(p) for p in (pep, centers, tracts, tiger)},
        ),
        counties=out,
    )
    OUT.write_text(json.dumps(doc, separators=(",", ":"), ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"counties: {len(out)} counties, deaths {totals}, population {doc['totals']['pop2025']:,} -> {OUT}")


if __name__ == "__main__":
    main()
