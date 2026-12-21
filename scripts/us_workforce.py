#!/usr/bin/env python3
"""US atlas with published employment histories. See US_ATLAS.md for source scope and replay."""
import argparse
from collections import Counter
import csv
from hmac import compare_digest
import io
from pathlib import Path
import sys
import tomllib
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import us_weather as wx
from us_weather import net, site, require

CAPTURE = "fb99ee925731e1182e94f546fa96849548664b24319fa5900cc3e23354fc31b1"
BASE = "https://data.bls.gov/cew/data/api/"
YEARS = tuple(str(y) for y in range(2019, 2026))
INDUSTRIES = {"812210": "Funeral homes and funeral services", "812220": "Cemeteries and crematories"}
OWNERS = {"5": "Private", "3": "Local government", "2": "State government", "1": "Federal government"}
FORMER = {f"09{i:03d}" for i in range(1, 16, 2)}
COMMON = "area_fips own_code industry_code agglvl_code size_code year qtr disclosure_code".split()
ANNUAL = ("annual_avg_estabs annual_avg_emplvl total_annual_wages taxable_annual_wages "
          "annual_contributions annual_avg_wkly_wage avg_annual_pay").split()
QUARTER = ("qtrly_estabs month1_emplvl month2_emplvl month3_emplvl total_qtrly_wages "
           "taxable_qtrly_wages qtrly_contributions avg_wkly_wage").split()
LIMITS = ("BLS QCEW unadjusted employment and nominal payroll by place of work. Separate ownerships. "
          "No facility jobs, staffing hours, case counts or capacities inferred.")


def _source():
    folder = HERE.parent/"registries"
    raw = (folder/"sources.toml").read_bytes()
    excluded = site.checked(folder/"excluded_sources.toml",
                            "73c5677bab1875e14abf2b749872dbc578e7b01fc21f6371fffab6eb1eb62eab")
    rows = [r for r in tomllib.loads(raw.decode())["source"] if r["id"] == "2.02"]
    expected = dict(name="QCEW", publisher="BLS", tier="T0", verification="V", access="CSV API",
                    disposition="Admitted", status="active")
    require(len(rows) == 1 and expected.items() <= rows[0].items() and
            all(r["source_id"] != "2.02" for r in tomllib.loads(excluded.decode())["excluded"]),
            "workforce registry changed")
    return dict(id="2.02", **expected, registry_sha256=site.digest(raw), capture=CAPTURE, base=BASE,
                industries=INDUSTRIES, owners=OWNERS, years=list(YEARS), limits=LIMITS)


def _files():
    for year in YEARS:
        for code in INDUSTRIES:
            for q in "a1234":
                yield f"{year}-{q}-{code}.csv", f"{BASE}{year}/{q}/industry/{code}.csv", year, q.upper(), code


def capture(folder):
    """Reacquire the exact dated slices. Revised bytes require a new source review."""
    _source()
    site.new_output(folder)
    index = {}
    for name, url, *_ in _files():
        with urlopen(url, timeout=90) as stream:
            require(stream.status == 200 and stream.url == url, "unexpected BLS response")
            raw = stream.read(2000001)
            require(raw.startswith(b'"area_fips"') and len(raw) <= 2000000, "invalid BLS response")
            index[name] = dict(url=url, updated=stream.headers["Last-Modified"], size=len(raw),
                               sha256=site.write_new(folder/name, raw))
    pin = site.write_new(folder/"index.json", site.encoded(index))
    require(compare_digest(pin, CAPTURE), "BLS capture changed")
    return dict(files=len(index), index_sha256=pin)


def _area(area, level, year):
    if level == "48":
        return None, "metro"
    if level == "18":
        require(area == "US000", "invalid national geography")
        return "US", "national"
    require(level in ("58", "78") and len(area) == 5 and area.isdigit() and
            (area[2:] == "000") == (level == "58"), "invalid area level")
    if area[:2] in ("72", "78"):
        return None, "territory"
    require(area[:2] in site.STATES, "unknown state")
    if level == "58":
        return site.STATES[area[:2]], "state"
    if area.endswith("999"):
        return None, "unallocated"
    if area.startswith("09"):
        require((year < "2024") == (area in FORMER), "Connecticut geography changed")
    return area, "former_ct" if area in FORMER else "county"


def _cell(flag, fields, annual):
    require(flag in ("", "N", "-") and len(fields) == (7 if annual else 8)
            and all(v.isascii() and v.isdigit() for v in fields), "invalid disclosure or measurement")
    nums = list(map(int, fields))
    status = {"": "published", "N": "withheld", "-": "unavailable"}[flag]
    if flag:
        require(not any(nums[1:]) and (flag == "N" or not nums[0]), "unexpected nondisclosed values")
        nums[1:] = [None]*(len(nums)-1)
    cell = dict(status=status, establishments=None if flag == "-" else nums[0])
    if annual:
        cell.update(jobs=nums[1], payroll=nums[2], weekly=nums[5], pay=nums[6])
    else:
        cell.update(months=nums[1:4], payroll=nums[4], weekly=nums[7])
    return cell


def _reconcile(periods):
    require(set(periods) == set("A1234"), "missing period")
    a = periods["A"]
    qs = [periods[str(i)] for i in range(1, 5)]
    if all(v["establishments"] is not None for v in [a, *qs]):
        require(abs(4*a["establishments"]-sum(q["establishments"] for q in qs)) <= 2,
                "establishment average differs")
    if any(v["status"] != "published" for v in [a, *qs]):
        return False
    require(abs(12*a["jobs"]-sum(sum(q["months"]) for q in qs)) <= 6, "employment average differs")
    require(a["payroll"] == sum(q["payroll"] for q in qs), "payroll differs")
    return True


def load_capture(folder):
    source = _source()
    manifest = site.decode(site.checked(folder/"index.json", CAPTURE))
    require(set(manifest) == {f[0] for f in _files()}, "incomplete capture")
    accounts, scope, disclosure = {}, Counter(), Counter()
    for name, url, year, q, code in _files():
        file = manifest[name]
        require(file["url"] == url, "unexpected BLS endpoint")
        raw = site.checked(folder/name, file["sha256"], file["size"])
        reader = csv.reader(io.StringIO(raw.decode("ascii"), newline=""), strict=True)
        annual = q == "A"
        header = COMMON+(ANNUAL if annual else QUARTER)
        require(next(reader, [])[:len(header)] == header, "unexpected BLS fields")
        for row in reader:
            require(len(row) == (38 if annual else 42), "truncated row")
            fips, owner, industry, level, size, y, period, flag = row[:8]
            require((industry, size, y, period) == (code, "0", year, q) and owner in OWNERS, "wrong slice")
            area, kind = _area(fips, level, year)
            scope[kind] += 1
            if area is None:
                continue
            cell = _cell(flag, row[8:len(header)], annual)
            disclosure[cell["status"]] += 1
            table = accounts.setdefault(code, {}).setdefault(owner, {}).setdefault(area, {}).setdefault(year, {})
            require(q not in table, "repeated period")
            table[q] = cell
    full = total = 0
    for code in INDUSTRIES:
        require(set(accounts[code]["5"]["US"]) == set(YEARS), "incomplete US controls")
        for areas in accounts[code].values():
            for history in areas.values():
                for periods in history.values():
                    full += _reconcile(periods)
                    total += 1
    require(total*5 == disclosure.total(), "period totals differ")
    source.update(files=manifest, rows=scope.total(), scope=scope, disclosure=disclosure,
                  series_years=total, fully_disclosed=full)
    return accounts, source


def _compare(counties, profiles, accounts):
    """Compare like geographies, without joining an employer to any specific listing."""
    result = {}
    for industry in INDUSTRIES:
        funeral = industry == "812210"
        rows = []
        for key, county in counties.items():
            series = accounts[industry]["5"].get(key, {})
            establishments = series.get("2025", {}).get("A", {}).get("establishments")
            if not establishments:
                continue
            places, osm = Counter(county["places"]), Counter(county["mapped"])
            screened = places["ov_funeral"] if funeral else places["ov_cemetery"] + places["ov_cremation"]
            mapped = bool(osm["funeral_home"] if funeral else osm["cemetery"] or osm["crematorium"])
            rows.append(dict(county=key, name=county["name"], state=county["state"],
                             establishments=establishments, screened=screened, mapped=mapped,
                             broader_funeral=places["ov_extended"] if funeral else None,
                             positive_years=[y for y in YEARS if series.get(y, {}).get("A", {}).get("establishments")],
                             deaths=profiles[key][-1]["deaths"]))
        result[industry] = sorted(rows, key=lambda r: (-r["deaths"], r["county"]))
    return result


def gaps(data, industry="812210", area="US", screen="unscreened"):
    """Private 2025 employer counties with distinct 2026 inventory checks."""
    require(industry in INDUSTRIES and screen in ("all", "unscreened", "unmapped", "neither"), "invalid screen")
    require(area in site.US | {"US"} or area in data["demography"]["profiles"], "unknown workforce area")
    rows = net._unpack(data["labor_gaps"])[industry]
    region = [r for r in rows if area in ("US", r["county"], r["state"])]
    chosen = [r for r in region if (screen not in ("neither", "unscreened") or not r["screened"])
              and (screen not in ("neither", "unmapped") or not r["mapped"])]
    totals = dict(positive_counties=len(region), matched=len(chosen), deaths=sum(r["deaths"] for r in chosen),
                  all_seven_years=sum(len(r["positive_years"]) == len(YEARS) for r in chosen),
                  establishment_sum=sum(r["establishments"] for r in chosen))
    return dict(industry=industry, owner="5", area=area, year="2025", screen=screen, totals=totals, rows=chosen,
                periods="2025 QCEW, resident deaths year ending June 2025, December 2026 inventories",
                limits="County comparisons only. Neither a site match nor evidence of an unserved area.")


def _attach(data, records):
    accounts, source = records
    valid = set(data["demography"]["profiles"]) | FORMER | site.US | {"US"}
    require(all(set(areas) <= valid for owners in accounts.values() for areas in owners.values()),
            "unmatched workforce geography")
    source["former_ct"] = {k: data["access"]["counties"][k] for k in sorted(FORMER)}
    data["meta"]["provenance"]["workforce"] = source
    data["meta"]["provenance"]["uses"]["workforce"] = ["geography", "value_source", "sensitivity"]
    data["workforce"] = net._pack(accounts)
    data["labor_gaps"] = net._pack(_compare(net._unpack(data["counties"]), data["demography"]["profiles"], accounts))
    return (HERE/"us_workforce.html").read_bytes()


def build(root, mapping, map_pin, folder, pin, output, *, supplement=None):
    records = load_capture(root/"qcew-2019-2025")
    def enrich(data):
        fragment = _attach(data, records)
        return fragment + (supplement(data) if supplement else b"")
    result = wx.build(root, mapping, map_pin, folder, pin, output, supplement=enrich)
    return dict(result, workforce_years=records[1]["series_years"])


def _read(folder, pin):
    data = wx._read(folder, pin)
    meta = data["meta"]["provenance"].get("workforce", {})
    require(all(meta.get(k) == v for k, v in _source().items()) and "workforce" in data and "labor_gaps" in data,
            "wrong workforce edition")
    return data


def _periods(series, area, year):
    if year in series.get(area, {}):
        return series[area][year]
    boundary = area.startswith("09") and (area in FORMER) != (year < "2024")
    return {q: dict(status="boundary" if boundary else "absent") for q in "A1234"}


def _delta(current, past):
    return {key: current[key]-past[key] if current.get(key) is not None and past.get(key) is not None else None
            for key in ("jobs", "establishments", "payroll", "pay", "weekly")}


def profile(data, area, industry="812210", owner="5", year="2025"):
    """Published history and independent benchmarks. Never difference areas to fill a gap."""
    counties = data["demography"]["profiles"]
    require(area in {"US"} | site.US | FORMER or area in counties, "unknown workforce area")
    require(industry in INDUSTRIES and owner in OWNERS and year in YEARS, "invalid workforce selection")
    series = net._unpack(data["workforce"])[industry].get(owner, {})
    history = {y: _periods(series, area, y) for y in YEARS}
    selected = history[year]
    current = selected["A"]
    months = [m for q in "1234" for m in selected[q].get("months", [None]*3)]
    extremes = None
    if None not in months:
        extremes = {label: dict(jobs=f(months), months=[i for i, n in enumerate(months, 1) if n == f(months)])
                    for label, f in (("peak", max), ("low", min))}
    state = site.STATES[area[:2]] if len(area) == 5 else area
    benchmarks = {k: _periods(series, k, year)["A"] for k in (state, "US") if k != area}
    universe = set(counties)
    if year < "2024":
        universe = {k for k in universe if not k.startswith("09")} | FORMER
    coverage = Counter(_periods(series, k, year)["A"]["status"] for k in universe)
    change = {y: _delta(current, history[y]["A"]) for y in sorted({"2019", str(int(year)-1)}) if "2019" <= y < year}
    return dict(area=area, industry=industry, owner=owner, year=year, history=history, benchmarks=benchmarks,
                change_since=change, monthly_extremes=extremes, us_county_disclosure=coverage)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("capture").add_argument("directory", type=Path)
    create = commands.add_parser("build")
    for arg in ("root", "mapping", "map_pin", "places", "places_pin", "directory"):
        create.add_argument(arg, type=str if arg.endswith("_pin") else Path)
    lookup = commands.add_parser("profile")
    compare = commands.add_parser("gaps")
    for cmd in (lookup, compare):
        cmd.add_argument("directory", type=Path)
        cmd.add_argument("pin")
        cmd.add_argument("--area", default="US")
        cmd.add_argument("--industry", choices=INDUSTRIES, default="812210")
    compare.add_argument("--screen", choices=("all", "unscreened", "unmapped", "neither"), default="unscreened")
    lookup.add_argument("--owner", choices=OWNERS, default="5")
    lookup.add_argument("--year", choices=YEARS, default=YEARS[-1])
    args = parser.parse_args()
    try:
        if args.command == "capture":
            result = capture(args.directory)
        elif args.command == "build":
            result = build(args.root, args.mapping, args.map_pin, args.places, args.places_pin, args.directory)
        else:
            data = _read(args.directory, args.pin)
            if args.command == "profile":
                result = profile(data, args.area, args.industry, args.owner, args.year)
            else:
                result = gaps(data, args.industry, args.area, args.screen)
            result.update(source=data["meta"]["provenance"]["workforce"], network_sha256=args.pin,
                          rights=data["meta"]["rights"], places=data["meta"]["provenance"]["places"]["terms"])
        sys.stdout.buffer.write(site.encoded(result))
    except (ValueError, OSError, KeyError, TypeError, IndexError, ImportError, EOFError, csv.Error) as exc:
        parser.error(f"workforce verification failed ({type(exc).__name__})")
