#!/usr/bin/env python3
"""Census Vintage 2025 county histories and geographic sensitivity. See US_ATLAS.md."""
import argparse
from collections import Counter
import csv
from hmac import compare_digest
import io
import math
from pathlib import Path
import sys
import tomllib
import urllib.request

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_access as lab
import us_network as net
import us_sites as site
from us_sites import require

BASE = "https://www2.census.gov/programs-surveys/popest/datasets/2020-2025/"
FILES = {
    "ages": ("counties/asrh/cc-est2025-agesex-all.csv", "9220eb2b4eabfd267a633665028164fced81d1b11c74425006e8a0bd6aeb8f7a"),
    "county": ("counties/totals/co-est2025-alldata.csv", "4f5a499d851e2cb48fd7a5405e5a9235453a8a66933657aacd10df0e264f35d5"),
    "nation": ("state/totals/NST-EST2025-ALLDATA.csv", "92188e29cb0a67dcf95afa7d6c47359409782f086478b70ea4128eb70e223ca9"),
}
YEARS = tuple(range(2021, 2026))
BANDS = tuple(f"AGE{a}{a+4}" for a in range(0, 85, 5)) + ("AGE85PLUS",)
FIELDS = ("prior", "pop", "deaths", "births", "migration", "residual", "age65", "age75", "age85")
LIMITS = ("Census Vintage 2025 resident estimates, July through June. Geographic exposure uses fixed "
          "2020 population shares. No inference of where a death occurred, who provided service, "
          "case volume, demand for a particular disposition, or future mortality.")


def _provenance():
    folder = HERE.parent / "registries"
    raw = (folder / "sources.toml").read_bytes()
    rows = [r for r in tomllib.loads(raw.decode())["source"] if r["id"] == "1.09"]
    expected = dict(name="Census PEP Vintage 2025 county characteristics (cc-est2025)",
                    tier="T0", status="active", publisher="US Census Bureau", verification="V",
                    disposition="Admitted", access="bulk")
    require(len(rows) == 1 and expected.items() <= rows[0].items(), "county age source changed")
    excluded = site.checked(folder / "excluded_sources.toml",
                            "73c5677bab1875e14abf2b749872dbc578e7b01fc21f6371fffab6eb1eb62eab")
    require(all(r["source_id"] != "1.09" for r in tomllib.loads(excluded.decode())["excluded"]),
            "county age source excluded")
    files = {key: dict(url=BASE + path, sha256=pin, source_id="1.09" if key == "ages" else None,
                       status="registered age characteristics" if key == "ages" else "research supplement only")
             for key, (path, pin) in FILES.items()}
    return dict(schema=1, vintage=2025, years=YEARS, basis="residence", files=files, limits=LIMITS,
                registry_sha256=site.digest(raw), excluded_sha256=site.digest(excluded))


def capture(directory):
    """The only network operation. Never replace an existing snapshot."""
    source = _provenance()
    site.new_output(directory)
    for path, pin in FILES.values():
        with urllib.request.urlopen(BASE + path, timeout=90) as response:
            raw = response.read(site.MAX_BYTES+1)
        require(compare_digest(site.digest(raw), pin), "unexpected PEP file")
        site.write_new(directory / Path(path).name, raw)
    return source


def _table(directory, name):
    path, pin = FILES[name]
    raw = site.checked(directory / Path(path).name, pin)
    reader = csv.DictReader(io.StringIO(raw.decode("cp1252"), newline=""), strict=True)
    require(reader.fieldnames and len(set(reader.fieldnames)) == len(reader.fieldnames), "bad PEP columns")
    for row in reader:
        require(None not in row and None not in row.values(), "wrong PEP column count")
        yield row


def _age(row):
    """Check the disjoint bands and sex totals before projecting nested age thresholds."""
    def count(key):
        value = int(row[key+"_TOT"])
        male, female = int(row[key+"_MALE"]), int(row[key+"_FEM"])
        require(min(male, female) >= 0 and male+female == value, "age components disagree")
        return value

    bands = [count(k) for k in BANDS]
    pop = int(row["POPESTIMATE"])
    require(pop == sum(bands) == int(row["POPEST_MALE"])+int(row["POPEST_FEM"])
            and sum(bands[13:]) == count("AGE65PLUS"), "age total mismatch")
    return dict(pop=pop, age65=sum(bands[13:]), age75=sum(bands[15:]), age85=bands[-1])


def _components(row, year):
    require(year in YEARS, "only complete July to June years")
    prior, pop = int(row[f"POPESTIMATE{year-1}"]), int(row[f"POPESTIMATE{year}"])
    births, deaths = int(row[f"BIRTHS{year}"]), int(row[f"DEATHS{year}"])
    migration, residual = int(row[f"NETMIG{year}"]), int(row[f"RESIDUAL{year}"])
    require(min(pop, prior, births, deaths) >= 0 and pop+prior > 0
            and births-deaths == int(row[f"NATURALCHG{year}"])
            and pop-prior == births-deaths+migration+residual, "inconsistent annual components")
    return dict(prior=prior, pop=pop, births=births, deaths=deaths, migration=migration, residual=residual)


def _sum(rows):
    return {key: sum(row[key] for row in rows) for key in FIELDS}


def histories(directory):
    """Validate the national and all state margins of each annual county panel."""
    source = _provenance()
    ages, profiles, controls, national = {}, {}, {}, {}
    for row in _table(directory, "ages"):
        key = row["STATE"] + row["COUNTY"], int(row["YEAR"])
        require(row["SUMLEV"] == "050" and 1 <= key[1] <= 7 and key not in ages, "invalid age key")
        ages[key] = _age(row)
    for row in _table(directory, "county"):
        state, county = row["STATE"], row["COUNTY"]
        require(state in site.STATES and len(county) == 3 and county.isdigit(), "invalid county")
        series = [_components(row, y) for y in YEARS]
        if row["SUMLEV"] == "040":
            require(county == "000" and state not in controls, "invalid state control")
            controls[state] = series
            continue
        code = state+county
        require(row["SUMLEV"] == "050" and county != "000" and code not in profiles, "invalid county key")
        require(ages.pop((code, 1))["pop"] == int(row["ESTIMATESBASE2020"])
                and ages.pop((code, 2))["pop"] == series[0]["prior"], "base populations differ")
        for period, values in enumerate(series, 3):
            group = ages.pop((code, period))
            require(group["pop"] == values["pop"], "different county vintages")
            values.update(group)
        profiles[code] = series
    require(not ages and len(profiles) == 3144 and controls.keys() == site.STATES.keys(), "incomplete counties")
    for row in _table(directory, "nation"):
        if row["SUMLEV"] in ("020", "030") or row["STATE"] == "72":
            continue
        state = row["STATE"]
        require(((row["SUMLEV"] == "010" and state == "00") or
                 (row["SUMLEV"] == "040" and state in controls)) and state not in national,
                "invalid national key")
        national[state] = [_components(row, y) for y in YEARS]
    require(set(national) == set(controls) | {"00"}, "missing control")
    for state, values in national.items():
        require(state == "00" or controls[state] == values, "state tables differ")
        subset = [v for k, v in profiles.items() if state == "00" or k[:2] == state]
        for i, parent in enumerate(values):
            sums = _sum([v[i] for v in subset])
            require(parent.items() <= sums.items(), "county totals disagree")
    source.update(counties=len(profiles), us=national["00"])
    return profiles, source


def _bridge(root, origins, profiles):
    """Retain original Census keys. Bridge only Connecticut using full TIGER boundaries."""
    geo = net.geo
    shapes = [shape for shape in geo.polygons(root / "bulk" / (geo.STEM+".zip")) if shape[0].startswith("09")]
    bridge = {}
    for level, points in origins.items():
        records = [dict(id=k, state="CT", lat_lon=[lat, lon]) for k, _, lat, lon in points if k.startswith("09")]
        geo.locate(records, shapes)
        require(all(r["geography"] == "interior" for r in records), "ambiguous Connecticut center")
        codes = {r["id"]: r["county_fips"] for r in records}
        require({codes.get(k, k[:5]) for k, *_ in points} == profiles.keys(), "incomplete origin geography")
        bridge[level] = codes
    return bridge


def build(root, mapping, pin, destination, *, places=None, weather=None):
    profiles, source = histories(root / "pep2025")

    def supplement(data, origins):
        require(net._unpack(data["counties"]).keys() == profiles.keys(), "unmatched facility counties")
        bridge = _bridge(root, origins, profiles)
        data["demography"] = dict(profiles=profiles, ct=bridge)
        data["meta"]["provenance"]["pep2025"] = source
        data["meta"]["provenance"]["uses"]["pep2025"] = ["value_source", "geography", "sensitivity"]
        fragment = (HERE / "us_demography.html").read_bytes()
        if places:
            fragment += (HERE / "us_places.html").read_bytes()
        return fragment + (weather(data) if weather else b"")

    return lab.build(root, mapping, pin, destination, supplement=supplement, places=places)


def _read(folder, pin):
    data = net.read(folder, pin)
    source = data["meta"]["provenance"].get("pep2025", {})
    require(source.get("schema") == 1 and source.get("files") == _provenance()["files"]
            and source.get("years") == list(YEARS), "unrecognized demographics edition")
    return data


def _rate(row):
    return round(2000*row["deaths"]/(row["pop"]+row["prior"]), 3)


def profile(data, area="US", year=2025, gaps=False):
    """County or aggregate time series plus a ranked set of counties to examine."""
    require(year in YEARS and (area == "US" or area in site.US or area in data["demography"]["profiles"]),
            "unknown scope or year")
    controls = net._unpack(data["counties"])
    series = data["demography"]["profiles"]
    ids, ranked = [], []
    for code, history in series.items():
        county = controls[code]
        if area not in ("US", code, county["state"]):
            continue
        firms, homes = county["county_employers"]["812210"], county["mapped"].get("funeral_home", 0)
        gap = bool(firms and not homes)
        if gaps and not gap:
            continue
        ids.append(code)
        row = history[year-YEARS[0]]
        ranked.append(dict(fips=code, name=county["name"], state=county["state"], gap=gap,
                           cbp_812210=firms, mapped_homes=homes, mapped_cemeteries=county["mapped"].get("cemetery", 0),
                           rate=_rate(row), **row))
    totals = []
    if ids:
        for i, y in enumerate(YEARS):
            row = _sum([series[k][i] for k in ids])
            totals.append(dict(year=y, rate=_rate(row), **row))
    ranked.sort(key=lambda r: (-r["deaths"], r["fips"]))
    return dict(area=area, gaps_only=gaps, counties=len(ids), year=year, annual=totals, top=ranked[:25])



def _exposure(weights, totals, deaths):
    """Sharp bounds if an unknown county distribution can put all weight at any one center."""
    low = high = 0
    estimates = []
    for code, n in weights.items():
        require(0 <= n <= totals[code] and totals[code] > 0, "invalid center weight")
        volume = deaths[code]
        if n == totals[code]:
            low += volume
        if n:
            high += volume
        estimates.append(volume * n / totals[code])
    return dict(proportional=round(math.fsum(estimates), 3), lower=low, upper=high)


def reach(data, role, *, year=2025, level="BG", remove=None, **scope):
    """Allocation sensitivity at 2020 origin scope, using complete county reference totals."""
    area, miles, local = lab.Scope(**scope)
    require(role in lab.SCENARIOS and year in YEARS and level in lab.LEVELS
            and role in data["access"][level], "invalid model selection")
    require(area == "US" or area in site.US or area in data["access"]["counties"], "unknown 2020 area")
    require(type(miles) in (float, int) and 0 < miles <= 500, "invalid threshold")
    catalog = net._unpack(data["catalog"])
    outage = lab._removal(catalog, role, remove)
    group = data["access"][level]
    demo = data["demography"]
    deaths = {k: h[year-YEARS[0]]["deaths"] for k, h in demo["profiles"].items()}
    population = Counter()
    bins = {k: Counter() for k in ("selected", "within", "beyond", "no_match", "crossing",
                                   "exposed", "newly_outside")}
    threshold = miles * net.MILE_METRES
    offset = 4 if local else 0
    for point, pair in zip(net._unpack(group["points"]), net._unpack(group[role]), strict=True):
        key, n, _, _ = point
        code = demo["ct"][level][key] if key.startswith("09") else key[:5]
        population[code] += n
        state = site.STATES[key[:2]]
        if area not in ("US", state, key[:5]):
            continue
        bins["selected"][code] += n
        j, d, backup, alt = pair[offset:offset+4]
        if outage is not None and j == outage:
            bins["exposed"][code] += n
            if d <= threshold and (alt is None or alt > threshold):
                bins["newly_outside"][code] += n
            j, d = backup, alt
        if j is None:
            bins["no_match"][code] += n
        else:
            bins["within" if d <= threshold else "beyond"][code] += n
            if catalog[j][2] != state:
                bins["crossing"][code] += n
    require(population.keys() == deaths.keys() and bins["selected"]
            and bins["selected"] == bins["within"] + bins["beyond"] + bins["no_match"], "incomplete geography")
    results = {k: _exposure(values, population, deaths) for k, values in bins.items()}
    return dict(year=year, area_2020=area, role=role, same_state=local, remove=remove, level=level,
                miles=miles, population_2020=sum(bins["selected"].values()), exposure=results)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    download = commands.add_parser("capture")
    download.add_argument("directory", type=Path)
    create = commands.add_parser("build")
    create.add_argument("root", type=Path)
    create.add_argument("mapping", type=Path)
    create.add_argument("pin")
    create.add_argument("directory", type=Path)
    report = commands.add_parser("profile")
    report.add_argument("--gaps", action="store_true", help="Positive CBP 812210 with no mapped home")
    model = commands.add_parser("reach")
    for command in (report, model):
        command.add_argument("directory", type=Path)
        command.add_argument("pin")
        command.add_argument("--year", type=int, choices=YEARS, default=2025)
    report.add_argument("--area", default="US", help="US, postal abbreviation or PEP county FIPS")
    model.add_argument("role", choices=lab.SCENARIOS)
    model.add_argument("--area", default="US", help="US, postal abbreviation or original 2020 county FIPS")
    model.add_argument("--level", choices=lab.LEVELS, default="BG")
    model.add_argument("--miles", type=float, default=10)
    model.add_argument("--same-state", action="store_true")
    model.add_argument("--remove")
    args = parser.parse_args()
    try:
        if args.command == "capture":
            result = capture(args.directory)
        elif args.command == "build":
            result = build(args.root, args.mapping, args.pin, args.directory)
        else:
            atlas = _read(args.directory, args.pin)
            if args.command == "profile":
                result = profile(atlas, args.area, args.year, args.gaps)
            else:
                result = reach(atlas, args.role, area=args.area, year=args.year, level=args.level,
                               miles=args.miles, local=args.same_state, remove=args.remove)
            result.update(limits=LIMITS, vintage=2025, network_sha256=args.pin, rights=atlas["meta"]["rights"])
            if args.command == "reach" and args.role in lab.PLACES:
                result["places"] = atlas["meta"]["provenance"]["places"]
        sys.stdout.buffer.write(site.encoded(result))
    except (ValueError, OSError, KeyError, TypeError, IndexError, ImportError) as exc:
        parser.error(f"demography verification failed ({type(exc).__name__})")
