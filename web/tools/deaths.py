"""Fetches weekly US death counts and writes data/deaths.json.

Two public sources, national and state totals only:
  * every weekly report of the national count since January 2024, with its revisions: CDC/NCHS
    provisional deaths, kept by report date in Carnegie Mellon Delphi's Epidata archive;
  * weekly deaths by state since January 2023, for how much each state's winters add: CDC/NCHS
    provisional counts, dataset r8kw-7aab.
"""

import collections
import datetime as dt
import json
import math
import pathlib
import urllib.parse
import urllib.request

OUT = pathlib.Path(__file__).resolve().parent.parent / "data" / "deaths.json"
AGENT = {"User-Agent": "static-site-build/1.0"}
LAGS = 13
SETTLED = 26

STATES = """Alabama AL|Alaska AK|Arizona AZ|Arkansas AR|California CA|Colorado CO|Connecticut CT|Delaware DE
District of Columbia DC|Florida FL|Georgia GA|Hawaii HI|Idaho ID|Illinois IL|Indiana IN|Iowa IA|Kansas KS|Kentucky KY
Louisiana LA|Maine ME|Maryland MD|Massachusetts MA|Michigan MI|Minnesota MN|Mississippi MS|Missouri MO|Montana MT
Nebraska NE|Nevada NV|New Hampshire NH|New Jersey NJ|New Mexico NM|New York NY|North Carolina NC|North Dakota ND|Ohio OH
Oklahoma OK|Oregon OR|Pennsylvania PA|Rhode Island RI|South Carolina SC|South Dakota SD|Tennessee TN|Texas TX|Utah UT
Vermont VT|Virginia VA|Washington WA|West Virginia WV|Wisconsin WI|Wyoming WY"""
CODES = dict(s.strip().rsplit(" ", 1) for line in STATES.splitlines() for s in line.split("|"))


def fetch(base, query):
    request = urllib.request.Request(f"{base}?{urllib.parse.urlencode(query)}", headers=AGENT)
    with urllib.request.urlopen(request, timeout=55) as response:
        return json.load(response)


def week_end(yearweek):
    """The Saturday that ends an MMWR week such as 202501."""
    year, week = divmod(yearweek, 100)
    jan4 = dt.date(year, 1, 4)
    first = jan4 - dt.timedelta(days=(jan4.weekday() + 1) % 7)
    return first + dt.timedelta(days=7 * week - 1)


def reports():
    found = collections.defaultdict(dict)
    for year in (2024, 2025, 2026):
        answer = fetch(
            "https://api.delphi.cmu.edu/epidata/covidcast/",
            {
                "data_source": "nchs-mortality",
                "signal": "deaths_allcause_incidence_num",
                "time_type": "week",
                "geo_type": "nation",
                "geo_value": "us",
                "time_values": f"{year}01-{year}53",
                "issues": f"{year}01-202653",
            },
        )
        if answer["result"] != 1:
            raise SystemExit(f"Delphi answered {answer['message']} for {year}")
        for row in answer["epidata"]:
            week = week_end(row["time_value"])
            found[week][(week_end(row["issue"]) - week).days // 7] = int(row["value"])
    first, last = min(found), max(found)
    weeks = [first + dt.timedelta(days=7 * i) for i in range((last - first).days // 7 + 1)]
    return {
        "first": first.isoformat(),
        # The last report on file is the one a week after the last week it covers.
        "rows": [[found[w].get(lag) for lag in range(1, LAGS + 1)] for w in weeks],
        # The latest count on file, for weeks old enough to have settled.
        "settled": [found[w][max(found[w])] if found[w] and max(found[w]) >= SETTLED else None for w in weeks],
    }


def season(rows):
    """Least squares on a level, a trend and one yearly wave: how far the wave swings, and its peak day."""
    grid = []
    for day, deaths in rows:
        t = (day - dt.date(2023, 1, 1)).days / 365.25
        grid.append(([1, t, math.cos(2 * math.pi * t), math.sin(2 * math.pi * t)], deaths))
    a = [[sum(x[i] * x[j] for x, _ in grid) for j in range(4)] + [sum(x[i] * y for x, y in grid)] for i in range(4)]
    for i in range(4):
        a[i] = [v / a[i][i] for v in a[i]]
        for j in range(4):
            if j != i:
                a[j] = [v - a[j][i] * w for v, w in zip(a[j], a[i])]
    level, _, c, s = (a[i][4] for i in range(4))
    return [round(math.hypot(c, s) / level, 4), round(math.atan2(s, c) / (2 * math.pi) * 365.25 % 365.25)]


def seasons():
    rows = fetch(
        "https://data.cdc.gov/resource/r8kw-7aab.json",
        {
            "$select": "state,week_ending_date,total_deaths,data_as_of",
            "$where": "`group`='By Week' AND week_ending_date>='2023-01-01'",
            "$limit": 50000,
        },
    )
    as_of = max(r["data_as_of"] for r in rows)[:10]
    # The newest weeks are still filling in, so they would read as a dip.
    settled = dt.date.fromisoformat(as_of) - dt.timedelta(weeks=12)
    deaths = collections.defaultdict(collections.Counter)
    for r in rows:
        day = dt.date.fromisoformat(r["week_ending_date"][:10])
        # CDC reports New York City apart from the rest of its state.
        state = "New York" if r["state"] == "New York City" else r["state"]
        if state in CODES and day <= settled and r.get("total_deaths"):
            deaths[CODES[state]][day] += int(r["total_deaths"])
    if len(deaths) != 51:
        raise SystemExit(f"expected 50 states and DC, found {len(deaths)}")
    return as_of, {code: season(sorted(d.items())) for code, d in sorted(deaths.items())}


as_of, by_state = seasons()
OUT.write_text(json.dumps({"asOf": as_of, "reports": reports(), "seasons": by_state}, separators=(",", ":")) + "\n")
print(f"{OUT.name}: {OUT.stat().st_size:,} bytes")
