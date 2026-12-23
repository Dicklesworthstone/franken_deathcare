# US deathcare atlas field guide
[Open and verify](#open-the-current-edition) · [Sites](#ways-to-investigate) · [Counties](#reading-the-county-histories) · [Listings](#compare-named-services) · [Winter](#winter-lab) · [Workforce](#workforce-and-payroll) · [Straight-line paths](#service-paths) · [Road access](#road-access) · [Service journeys](#service-journeys) · [Dates](#how-do-the-service-dates-change-access) · [Daily slots](#who-can-fit-into-the-same-dates) · [Two services](#how-many-appointments-can-both-services-share) · [Evidence](#evidence-and-rebuild)
## Open the current edition

With the research drive mounted, open `/Volumes/USBNVME16TB/franken_deathcare/L-ODBL/CURRENT/index.html` in a current desktop browser. Look for **CURRENT · 4e039ce52a6763167629** and open [**Service journeys**](#service-journeys) for two-leg road trips and disruption tests. Select **Field guide** from either page for a searchable copy of this document with 18 worked examples. You can also open `guide.html` beside `index.html`. After an update open a fresh tab from `CURRENT`. Only this folder selects the national atlas. All three pages work offline without a server, account or installation. For an inspection or a population road test, choose `roads.fdc` from this same folder.

The atlas represents observations across 50 states and DC. A record can describe a feature, credential, organization or regulatory lead. Several can describe one property. An apparently empty area can have missing evidence. The strongest uses are locating records to investigate, comparing inventories and testing the sensitivity of geographic assumptions.

The owner-only derivative includes © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), ODbL 1.0, from the [Geofabrik US extract](https://download.geofabrik.de/north-america/us/us.html). Keep it under `L-ODBL`, including replays, extracts and screenshots. Preserve attribution and share-alike metadata. The derivative stays outside AssetbaseCore, the government evidence directories, Git and operational decisions. The atlas grants no execution authority.

### Verify before using

Run from the repository root. This index identifies the Service journeys edition with the 2026-12-19 US map and road graph, Overture Places 2026-12-16.0, 2020 population centers, Census Vintage 2025 histories, BLS employment histories from 2019 through 2025, 2025 NOAA daily observations and state cremation shares from EPA’s 2020 NEI technical support document. Check all four atlas files against the [published digests](#verify-the-journey-evidence). A mismatch means stop and check the drive and edition before relying on the view.

```sh
base=/Volumes/USBNVME16TB/franken_deathcare
current="$base/L-ODBL/CURRENT"
index=6b156ae95dafaa86ba609a850bfb2c9be6743b5a713d7a93bc56eb5aa56aa2d8
printf '%s  %s\n' "$index" "$current/index.json" | shasum -a 256 -c - &&
  (cd "$current" && jq -er '.provenance.journeys as $j | "\(.html_sha256)  index.html", "\($j.html_sha256)  journeys.html", "\($j.road_file_sha256)  roads.fdc"' index.json | shasum -a 256 -c -)
```

Ten previews sit beside the atlas and the [offline guide](#the-offline-field-guide). `calendar.png` compares the January dates, `slots.png` shows overlapping arrival cohorts and `mix.png` shows the two services competing for the same funeral appointments. `journey.png` shows the Florida example, `closure.png` the replacement after a road exclusion, `impact.png` the Florida population test and `radius.png` the Colorado backup test. `preview.png` shows the national road map, `trip.png` traces the Socorro detour and `loss.png` shows the Dallas cemetery loss. Superseded atlas pages, previews and replays stay under `run-20261220082150/Archive/L-ODBL/`. Old links to `field-atlas`, `national-atlas` or district builds are obsolete. Government archives stay separate. The public cemetery explorer in `us-sites-20261220T080511Z/` belongs to its checksummed source capture. Keep it there alongside its records. Like the credential, licensing and historical VA readers, it answers narrower source questions.

## Ways to investigate

1. **Trace one site.** Select **All evidence** and search for `location:1` in New York. Albany Rural Cemetery has a state parcel reference and a corporation link. Inspect the public points, mapped outlines and reasons attached to each relationship. The five-mile radius includes 170 other county-assigned observations in this edition, including flagged ones. It can cross state boundaries.
2. **Test a missing marker.** In Access lab select Funeral home · OSM, United States, Block group, Any state and 10 miles. Remove the first ranked marker and inspect the alternative profiles. The origin map narrows to affected centers. Use **Restore marker** to return to the intact network. The same experiment is available from an eligible marker’s profile. Opening it from a profile resets the origin scope to national and permits state crossings.
3. **Check a disagreement.** Choose Cemetery · OSM, a one-mile radius and block groups. Switch to Cemetery · USGS. Both inventories cover centers representing 114,868,887 residents within a mile. OpenStreetMap alone covers 15,421,530 and USGS alone covers 18,865,352. Neither covers 182,293,512. Those are population weights at centers. Both inventories can satisfy the radius with different cemeteries. Shared GNIS identifiers also mean the inventories can have common source history.
4. **Find gaps worth investigating.** In **County trends** choose **National view**, then **Employer with no mapped home**. Select Marion County, FL from the ranking. Try **Share age 85+** or **Death change since 2021**. Select **View local records** to inspect the underlying evidence. A record with a county assignment links back through **Explore county history**.
5. **Test the assumptions.** Repeat the funeral-home removal and expand **See bounds**. Switch years, then change from block groups to tracts. The year changes the weights only. The markers, distances and 2020 origin populations stay fixed. To check a route, open [Road access](#road-access) and enter `350539781001`. A listing just over five miles away is more than 55 miles away by mapped roads. Then [investigate the backup](#why-is-there-only-one-trip-in-range) at a center whose first trip fits.

### Reproduce the examples from a terminal

The commands in this section use the Python standard library. Each requires the external index pin and verifies `index.json` and `index.html`. Output is JSON Lines. Observation IDs are snapshot-specific.

```sh
python3 -IB scripts/us_network.py find "$current" "$index" --id location:1 --radius-miles 5
python3 -IB scripts/us_access.py scenario "$current" "$index" funeral_home --remove osm:w:220487817
python3 -IB scripts/us_access.py scenario "$current" "$index" funeral_home --level TR --remove osm:w:220487817
python3 -IB scripts/us_access.py scenario "$current" "$index" crematorium --same-state
python3 -IB scripts/us_access.py scenario "$current" "$index" cemetery --miles 1
python3 -IB scripts/us_access.py scenario "$current" "$index" usgs_cemetery --level TR --area 36001 --miles 1
python3 -IB scripts/us_demography.py profile "$current" "$index" --area US --year 2025 --gaps
python3 -IB scripts/us_demography.py profile "$current" "$index" --area 36001
python3 -IB scripts/us_demography.py reach "$current" "$index" funeral_home --remove osm:w:220487817
python3 -IB scripts/us_demography.py reach "$current" "$index" crematorium --same-state --year 2025
python3 -IB scripts/us_demography.py reach "$current" "$index" cemetery --area 09001 --miles 1
```

Area selectors accept `US` or a two-letter state abbreviation. For a five-digit county code, `profile` and `audit` use Vintage 2025 reporting areas while `scenario` and `reach` use 2020 origins. Only `scenario` also accepts a populated 11-digit tract or 12-digit block-group GEOID at the selected resolution. Leading zeroes matter. `--miles` accepts a positive threshold up to 500. In access experiments a county selection filters origins only. The state constraint applies to destinations. A removal excludes one observation, or its entire group in group mode. An absent or ineligible ID fails. A valid marker with no nearest origins has zero impact in individual mode.

## Reading the county histories

The [Census county components](https://www2.census.gov/programs-surveys/popest/technical-documentation/file-layouts/2020-2025/CO-EST2025-ALLDATA.pdf) estimate deaths **by residence**. Year 2025 covers July 1, 2024 through June 30, 2025. The April–June 2020 partial period is excluded. Each year is from the same vintage. The annual rows include July 1 population, births, net migration and the residual needed to reconcile population change. The crude death rate divides deaths by the mean of the consecutive July populations and multiplies by 1,000. Small populations can make rates volatile. Age structure and the pandemic years affect comparisons.

| Period ending June 30 | Estimated US resident deaths |
|---|---:|
| 2021 | 3,438,423 |
| 2022 | 3,456,354 |
| 2023 | 3,154,285 |
| 2024 | 3,093,940 |
| 2025 | 3,101,603 |

The July 1, 2025 population is 341,784,857. Of these residents, 64,617,088 were at least 65, 27,928,937 at least 75 and 7,041,036 at least 85. These groups are nested. Adding them would count some people multiple times. No individual histories or locations of deaths enter the model.

The builder checks all 15,720 county years against the [county age tables](https://www2.census.gov/programs-surveys/popest/datasets/2020-2025/counties/asrh/) and reconciles the annual population components to [state and national controls](https://www2.census.gov/programs-surveys/popest/datasets/2020-2025/state/totals/). County age characteristics use source 1.09. The county and national components files are research supplements without operational admission. Selecting an earlier year does not reconstruct the facility inventory for that year.

In the **373 counties** with a positive 2023 employer count and no mapped funeral home, the 2025 estimates total **252,077 resident deaths** and 22,855,211 residents. This is a way to prioritize licensing research. It cannot tell us how many families lacked service. The screen counts all county-assigned map observations, including flagged records. Another 1,665 counties lack a published employer count and are listed separately. The map recalculates its color breaks for the selection. Use the values in the table to compare across views.

`profile` returns all five years for the selection and up to 25 counties ranked by resident deaths in the requested year. A filter matching no county returns an empty history. The browser supports additional rankings, including absolute change in deaths since 2021.

## What the experiment computes

[Census mean centers of population](https://www.census.gov/geographies/reference-files/2020/geo/2020-centers-population.html) provide resident weights and representative coordinates. The loader verifies the five files by SHA-256, checks key widths and uniqueness, and reconciles resident counts at every parent, including zeroes. It separates Puerto Rico before checking the national total. The 331,449,281 residents reconcile through 51 state equivalents and 3,143 original 2020 counties. The atlas uses 3,144 TIGER/Line 2023 county equivalents for facilities and employer controls. A change such as Connecticut’s reporting geography is never handled by assuming the two sets of county codes coincide.

| Census representation | Included areas | Zero population | Modeled origins |
|---|---:|---:|---:|
| Block groups (BG) | 239,780 | 1,343 | 238,437 |
| Tracts (TR) | 84,414 | 566 | 83,848 |

Each populated origin assigns its full population to the nearest eligible marker. These four baseline inventories remain available alongside the [five Places scenarios](#compare-named-services).

| Destination | Eligible markers | Selection |
|---|---:|---|
| Funeral home | 5,813 | OpenStreetMap funeral home role |
| Crematory | 199 | OpenStreetMap crematorium role |
| Cemetery · OSM | 186,786 | OpenStreetMap cemetery role |
| Cemetery · USGS | 187,790 | State-consistent USGS cemetery interiors |

All four require a clear county interior. An angular screen of 0.0001° identifies boundary cases. It does not bound positional error. OpenStreetMap markers with review flags, including animal, lifecycle or tagged-member concerns, are excluded. A polygon contributes a representative interior point of its largest component. It may be far from an entrance. USGS points remain independent observations in the calculation, including points with no corresponding outline. The cemetery comparison always uses both **intact** inventories under the chosen border rule.

The search ranks unit-sphere chord distances and converts them to great-circle metres with radius 6,371,008.8 m. Ties to a micrometre break by observation ID. Distances are stored to the nearest metre. A mile is 1,609.344 m. The threshold is inclusive. For each origin, scale and inventory the file stores the closest two distinct observations nationwide and the closest two in the origin state. Group mode uses two distinct groups. The first available destination wins. Removing it selects the runner-up if available. The page and CLI can evaluate a single loss without rerunning a spatial search. Arbitrary combinations of losses require additional neighbors.

- **Within + beyond + no match** equals the selected population. No match remains visible even when the distance mean falls after a constraint. The mean and 90th percentile weight assigned residents only. The percentile is the first distance reaching 90% of that weight.
- **Exposed** counts residents whose nearest marker is removed under the selected policy. Reassigned residents plus those losing a match equal exposed residents. **Newly out** counts only those previously within range and now beyond it or unmatched.
- **Across state lines** uses the destination after any removal. **Constrained** compares intact first choices across the two border rules. Neither is a prediction of actual travel.
- **Rank** orders independent single removals by newly outside population, then exposed population, then ID. The first 20 appear. Rows are alternatives, so summing their impacts has no multi-removal interpretation.

### A useful warning from the data

The leading ten-mile OpenStreetMap funeral-home experiment removes a marker in Fort Bend County, TX. Its 2023 county control reports 11 employer establishments under NAICS 812210 while the map has one funeral-home marker. Its single removal puts 538,063 modeled residents newly outside ten miles using block groups and 546,915 using tracts. This large result is a reason to research missing establishments. It cannot establish a business’s customers, share or criticality. A missing Census row remains unknown. Business establishments, licenses and map features have different units and vintages.

At national scale, 9,782,758 residents have a nearest mapped funeral-home marker across a state line using block groups. Requiring an in-state crematory leaves 14,349,147 residents without a marker. Sparse tagging, duplicates and historic features affect the result. There are no road times, ferry schedules, legal restrictions, preferences, ownership networks, opening hours, capacity constraints, verified current operations or remaining grave inventory in these assignments.

### What the death weights mean

The death-weighted experiment holds the map and 2020 population centers fixed. It redistributes each county’s estimated resident deaths across those centers in proportion to population. The bounds allow any distribution within a county. They measure geographic uncertainty only and cannot establish a facility’s case volume.

For each reporting area let `D` be the estimated resident deaths for the chosen year, `N` the full 2020 population at its centers and `n` the subset meeting a condition, such as moving out of range after removal. The proportional contribution is `D × n / N`. The lower bound includes all of `D` only if every populated center qualifies. The upper bound includes all of `D` if any center qualifies. Sum contributions across reporting areas. Within, beyond and no match add to the selected proportional total before rounding. Bounds apply to one condition at a time. They cannot be added or interpreted as confidence intervals.

| Fort Bend marker removed, national origins, 10 miles, 2025 | Block groups | Tracts |
|---|---:|---:|
| Residents newly outside | 538,063 | 546,915 |
| Estimated resident deaths newly outside, proportional | 3,093.971 | 3,146.454 |

For block groups the bounds are **0 to 35,538**. The browser rounds the proportional value to 3,094. This sensitivity is a reason to check the local map before interpreting the result. As a separate test, requiring a crematory in the same state leaves 140,218 estimated resident deaths without a matching marker. That result is insensitive to allocation within counties because whole states lack eligible markers.

Connecticut changed from eight 2020 counties to nine planning regions. The builder checks each of its 2,705 populated block-group centers and 876 tract centers against full TIGER/Line 2023 boundaries. Every center must have an unambiguous interior match. Other states use matching county codes. The denominator always includes the entire reporting area, even when the selected 2020 county covers only part of it. For example, `reach --area 09001` selects the original Fairfield County origins, while `profile --area CT` lists the nine modern reporting areas.

## Compare named services

The opening view shows the screened funeral listings. Click **Funeral listings** to see all 35,216 primary funeral-service records, including flagged ones. Select **All evidence** to search across sources. A profile shows provider update dates, release, revision, score, reported status, review reasons and possible links. A high score can accompany a wrong category. A listing may describe a trade name, an intermediary, a historical site or a business already represented by another record.

| Access lab selection | CLI role | Eligible destinations |
|---|---|---:|
| Places · Funeral · screened | `ov_funeral` | 19,726 listings |
| Places · Funeral · broader | `ov_extended` | 32,788 listings |
| Places · Funeral · group loss | `ov_cluster` | 18,783 groups |
| Places · Cremation service | `ov_cremation` | 794 listings |
| Places · Cemetery | `ov_cemetery` | 674 listings |

The primary category must match the selected service. All screens require a name, clear county interior and no flagged animal terms. The strict screen requires reported open status and a score of at least 0.80. For funeral services it also requires a word in the name or brand such as funeral, funeraria, mortuary or undertaker. See [the exact expressions and source checks](us_places.py). The broader screen accepts a missing status, a score down to 0.50 and a name without that cue. It still excludes closures and missing scores. Both thresholds are research choices. Neither is a calibrated probability of operation. A cremation service can outsource the procedure.

**Check gaps** starts with 371 of the 373 employer counties missing an OpenStreetMap home. Each of these 371 has a screened listing. Their 2025 resident death estimates sum to 250,822. Select **OSM gap · none screened** to inspect the remaining two. Sutter County, CA has six broader candidates and Orleans County, VT has five. Together they account for 1,255 estimated resident deaths. Each reports three funeral-service employers. In Sutter, three listings fail only the name check. In Orleans, a listing named Curtis Britch Funeral Home lacks reported status. Select a county, then **View local records** and inspect the broader-only records beneath the map. The reasons partition the extra listings, so an ambiguous name with unknown status counts once.

**Compare inventories** measures the same population against both sources. At ten miles with block groups and state crossings allowed, centers representing 321,598,241 residents are near a screened listing. The broader rule raises this to 325,384,444. The table splits all 331,449,281 residents into four exclusive sets for the strict comparison. The bar always shows intact inventories, even during a removal. Both sources can describe the same site or different sites within range.

| Within ten straight-line miles | Residents at 2020 centers |
|---|---:|
| Both a screened listing and an eligible OpenStreetMap funeral home | 269,777,227 |
| Screened listing only | 51,821,014 |
| OpenStreetMap home only | 836,157 |
| Neither | 9,014,883 |

### Can two listings fail together?

Group loss removes all screened funeral listings connected by steps of at most 100 metres within one state. Distances use the nearest actual member of each group. The next choice must belong to a different group. The smallest observation ID names the group. Proximity never merges identities or establishes common ownership.

This sensitivity test has 852 groups with multiple members. The largest has seven. A chain can span more than 100 metres and can cross county lines. The extra-impact ranking counts residents whose nearest and backup listings were both in range but whose nearest alternative group is outside it or absent. Each row is a separate experiment. Distinct establishments can share a building and duplicates can lie farther apart.

Try **Places · Funeral · group loss** at the national ten-mile default. In Lewis and Clark County, MT, the Retz and Anderson Stevenson Wilke entries illustrate the difference. Removing either alone puts zero additional residents outside the radius. Losing both reassigns 76,005 residents and moves 68,959 beyond ten miles. With 2025 weights the proportional estimate is 714.998 resident deaths with bounds of 0 to 875. The origins can span several counties. These are hypothetical geographic exposures. They provide no evidence of a closure or a firm's workload.

```sh
python3 -IB scripts/us_places.py audit "$current" "$index" --screen found
python3 -IB scripts/us_places.py audit "$current" "$index" --screen missing
python3 -IB scripts/us_places.py audit "$current" "$index" --area 06101
member=ov:ad7d4150-816e-4551-bcd3-9e19303181ea
python3 -IB scripts/us_network.py find "$current" "$index" --id "$member"
python3 -IB scripts/us_access.py scenario "$current" "$index" ov_funeral --remove "$member"
python3 -IB scripts/us_access.py scenario "$current" "$index" ov_cluster --remove "$member"
python3 -IB scripts/us_access.py scenario "$current" "$index" ov_extended
python3 -IB scripts/us_access.py scenario "$current" "$index" ov_cremation --same-state --level TR
python3 -IB scripts/us_access.py scenario "$current" "$index" ov_cemetery --area NY
python3 -IB scripts/us_demography.py reach "$current" "$index" ov_cluster --remove "$member"
```

`audit` reports totals and up to 25 counties ranked by estimated resident deaths. Use `--screen gap` for the parent set. Missing employer counts stay unknown. The grouped scenario accepts any member ID and returns the representative, the full member list and `shared_exposure`. A county's group count uses the representative's county. The protocol compares sources separately and never adds their facility counts together.

## Winter lab

**Winter lab** asks how far residents would be from another destination if a weather event took many sites out of the network together. Choose a date in 2025, or select a month to jump to its earliest day with the highest national trigger count. The bars count triggered destinations before any decision about missing data. A local selection changes the residents under study. Weather still affects destinations nationwide.

Start with **Funeral · screened**, January 22, three consecutive days with highs at or below 0°C, block groups, any state and ten miles. The screen has 19,726 listings. Station readings trigger 9,026 of them, leave 9,715 below the disruption threshold and give no conclusive answer for another 985. The model keeps those 985 available by default. Change **Unknown weather** to **Withhold too** to see how sensitive the answer is.

| January 22, 2025 scenario | Keep unknown | Withhold unknown |
|---|---:|---:|
| Listings removed nationally | 9,026 | 10,011 |
| Residents reassigned | 117,935,113 | 128,260,967 |
| Residents needing a third or later option | 112,030,059 | 122,672,566 |
| Residents reassigned to listings with unknown weather | 54,570,297 | 0 |
| Residents newly outside ten miles | 73,381,892 | 88,190,442 |
| Residents still within ten miles | 248,216,349 | 233,407,799 |
| Median extra distance among reassigned residents | 19.397 km | 35.158 km |
| 90th percentile extra distance | 67.679 km | 210.747 km |

The missing-weather rule changes the number newly beyond ten miles by **14,808,550**. Select **Receiving sites** to see why. The largest modeled gain in the default run goes to an Illinois listing with unknown weather. Its nearest-center population increases from 38,988 to 5,222,588. This implausibly large catchment identifies where the unconstrained model breaks down. Neither that location's availability nor its ability to serve the displaced population has been established.

Select any center on the map for the before and after distances. Open either record to examine the station history and source evidence. **Counties** ranks the newly uncovered population and links to annual histories. **Removed sites** ranks displaced population at each original destination. **Receiving sites** shows the 25 largest gains among retained destinations, with population before and after for the selected origins. The CLI returns the top 20 and all affected county totals.

### What was measured

The [NOAA GHCN-Daily station catalog and documentation](https://www.ncei.noaa.gov/pub/data/ghcn/daily/readme.txt) and [calendar-year file](https://www.ncei.noaa.gov/pub/data/ghcn/daily/by_year/) are pinned to release `3.35-upd-2026121918`, [DOI 10.7289/V5D21VHZ](https://doi.org/10.7289/V5D21VHZ). Source 5.06 remains provisional. [us_weather.py](us_weather.py) scans 36,431,093 rows, selects US stations in the 50 states and DC and rejects readings with a nonblank quality flag. Days with no usable measurement stay missing. Station days can end at different local times.

| Field | Usable readings | Flagged readings excluded | Qualifying stations | Linked markers out of 426,719 |
|---|---:|---:|---:|---:|
| Daily maximum air temperature (TMAX) | 2,603,573 | 4,371 | 7,427 | 425,596 |
| Snow depth on the ground (SNWD) | 2,525,876 | 1,366 | 7,693 | 413,354 |

For each field separately, a station needs at least 60 usable days across January–March and November–December combined. Each county-assigned point uses the nearest such station within 50 km, with station ID breaking ties. The station stays fixed through the year, including on days with gaps. There is no interpolation. This range and coverage rule is an analyst choice. Mountains, coastlines and local conditions can make a nearby station a poor proxy.

For example, find `location:1` and expand **Daily station history**. Albany Rural Cemetery uses Albany International Airport for daily highs (6,881 m away, 365 readings) and Troy L&D for snow depth (6,264 m, 269 readings). On January 22 the reported high was −7.7°C. Snow depth was missing. Select a calendar square to read a value. Red marks a third or later consecutive nonpositive high or at least 15 cm of snow on the respective calendar. Those two reference thresholds stay fixed in the site view.

* Cold runs use one, three or five days ending on the selected date. TMAX values use tenths of a degree Celsius, including 505,239 maxima derived from hourly observations. Any positive high rules out a run. Otherwise incomplete history, including dates before January 1, yields unknown.
* Snow uses one day's depth in millimetres. Thresholds are 50, 150 or 300 mm. The 67,057 traces stay distinct from zero and missing values and fall below every selectable threshold. Depth does not measure new snowfall.

### How reassignment works

Pick one of the eight ungrouped inventories. Each marker is evaluated separately, so nearby listings sharing a station can disappear together. The experiment holds the initial inventory and 2020 population constant. It replays 2025 observations against those inputs, including records collected later. The single-group removal in Access lab remains a separate test of duplicate risk.

For each affected origin the Python solver searches all remaining eligible destinations on the sphere. The browser uses the stored backup if it survives and searches the remaining points when both original choices fail. **Same state** applies to the initial and replacement choices. The radius classifies the result after assignment. A replacement can lie beyond it. **Lost last match** counts residents whose original match disappeared without a replacement. Residents unmatched before the shock stay outside that count. Median and tail distances use population-weighted nearest ranks of the increase in rounded metres among reassigned residents only. The annual weighting uses the [county allocation bounds](#what-the-death-weights-mean) above. It cannot estimate deaths on the selected day or attribute a death to weather.

Air and snow observations cannot establish frozen ground, grave availability, road closures, provider operations or losses of actual service. No site has a maximum load in this experiment. Inspect very large gains, unknown readings, duplicate candidates and changes across geographic resolutions before interpreting a result.

### Replay a disruption

Use the verified `current` and `index` above. History uses the Python standard library. The stress solver also requires NumPy and SciPy. The first two stress commands reproduce the table. The last two compare different inventories, geographic scales and border rules.

```sh
python3 -IB scripts/us_weather.py history "$current" "$index" location:1
python3 -IB scripts/us_weather.py stress "$current" "$index" 2025-01-22
python3 -IB scripts/us_weather.py stress "$current" "$index" 2025-01-22 --withhold-unknown
python3 -IB scripts/us_weather.py stress "$current" "$index" 2025-01-22 --role ov_cremation --area NY --cold-days 5
python3 -IB scripts/us_weather.py stress "$current" "$index" 2025-01-22 --role cemetery --area NY --level TR --same-state --snow-mm 150
```

## How much could nearby alternatives absorb?

[us_headroom.py](us_headroom.py) uses the same verified CURRENT atlas as Winter lab. This command-line experiment caps growth at each surviving destination and permits reassignment to any eligible alternative inside the radius. The cap is a scenario assumption in resident equivalents. It does not measure funeral cases, crews, cemetery space, retorts or actual facility capacity.

### Read the result

Use the January 22 scenario above. Of the 117,935,113 residents whose nearest listing changes, 2,522,571 already lived beyond ten miles. That leaves **115,412,542** residents who were inside ten miles and lost their first choice. The solver examines 428,207 links from displaced centers to alternatives. It finds two distinct constraints.

* **Geography** leaves 73,381,892 residents with no alternative inside ten miles. Increasing capacity at the surviving sites cannot restore their proximity.
* **Spare capacity** determines how many of the remaining 42,030,650 residents can keep a destination within ten miles. Each surviving listing retains everyone initially assigned within range. In a 25% scenario, a site starting with 123 residents can take 30 more. The model rounds down independently at each site. Of the 2,526 reachable alternatives, 26 have no initial residents within range and therefore no extra space under this rule.

| Extra space per listing | Recovered with nearest only | Best recovery across all alternatives | Additional recovery from wider choice | Newly outside including both constraints |
|---|---:|---:|---:|---:|
| 0% | 0 | 0 | 0 | 115,412,542 |
| 10% | 1,970,828 | 3,677,224 | 1,706,396 | 111,735,318 |
| 25% | 4,340,036 | 8,358,588 | 4,018,552 | 107,053,954 |
| 50% | 7,394,292 | 14,949,083 | 7,554,791 | 100,463,459 |
| 100% | 11,935,493 | 23,833,266 | 11,897,773 | 91,579,276 |

The 25% rule provides 9,689,745 extra places in total. Some are too far away to help. A group of origins representing 40,904,014 residents can reach only 1,926 of the alternatives. Together those sites have room for 7,231,952. The difference of **33,672,062** is the capacity shortfall even under the best allocation. Withholding destinations with unknown weather as well reduces the best recovery to 7,831,620 and raises the geographic loss to 88,190,442.

The radius matters when reading **nearest_pressure**. The Illinois listing that gains 5,183,600 residents in the unlimited-distance browser receives only 155,676 of them within ten miles. A New Jersey listing leads this restricted ranking with 3,214,253 residents. The ranking describes where people would go before imposing the limits. It does not identify a unique optimal assignment.

### Who gets the scarce space?

`--area` selects which displaced residents compete. Baseline assignments still include all US origins under the selected border rule, so an out-of-area resident already assigned to a surviving site keeps that place. Other displaced residents are excluded. A local run therefore gives the selected area first claim on spare space.

`--focus` keeps the competition intact and measures how different equally good allocations affect a subset. At 25% growth, between **114,608 and 175,083 Illinois residents** can be recovered while the national total stays at 8,358,588. With only New York origins competing at tract resolution, the corresponding Albany County range is 0 to 5,266. Each range describes a single subset. Multiple counties cannot necessarily achieve their upper bounds together. Both switches accept state abbreviations or 2020 county codes. Connecticut losses are reported under the later planning-area geography.

### Verify the allocation

The solver combines centers with identical sets of reachable destinations. A flow network connects the source to each such group with a limit equal to its population, the group to every reachable destination, and each destination to the sink with a limit equal to its spare space. The integral maximum flow permits splitting a center across sites. It maximizes proximity without optimizing travel distance, preserving family preferences or inferring road access.

Every result checks flow conservation and the limits on each arc. The residual graph identifies a set of groups whose reachable sites lack enough space. The population outside those groups plus all spare space at their neighbors bounds total recovery from above. The solver requires this bound to equal the feasible flow. For a focus area it also solves the focus alone and the rest alone. The focus maximum gives the upper endpoint. Subtract the rest's maximum from the overall optimum for the lower endpoint. Either partial solution extends to an overall optimum by augmenting paths that preserve flow already leaving the source for that subset.

Use the same NumPy and SciPy environment as Winter lab. `--extra-pct` accepts up to ten distinct integer percentages between 0 and 500. A run exceeding five million candidate links stops before allocating the flow graph. Reduce the radius or the origin selection to run a smaller experiment. Reducing the origin selection changes who competes.

```sh
python3 -IB scripts/us_headroom.py "$current" "$index" 2025-01-22 --focus IL
python3 -IB scripts/us_headroom.py "$current" "$index" 2025-01-22 --withhold-unknown --extra-pct 25
python3 -IB scripts/us_headroom.py "$current" "$index" 2025-01-22 --area NY --focus 36001 --level TR --extra-pct 25
python3 -IB scripts/us_headroom.py "$current" "$index" 2025-01-22 --area NY --level TR --role cemetery --same-state --snow-mm 150 --extra-pct 25
python3 -IB -Werror scripts/test_us_headroom.py "$current" "$index"
```

The last command exercises the actual edition and writes `target/test-logs/us-headroom.jsonl`. It checks the optimum and both focus endpoints against exhaustive allocations in 75 small networks, compares the top 20 destinations with a separate nearest-neighbor calculation and covers both origin scales, missing data, cross-border choices and no alternatives.

## Workforce and payroll

**Workforce** links any county-assigned atlas record to BLS quarterly and annual evidence for the surrounding area from 2019 through 2025. Compare funeral homes and funeral services (812210) with cemeteries and crematories (812220). The measurements describe local employment by industry and ownership. They cannot supply staffing or throughput for a named facility.

### Read one market

From Albany Rural Cemetery (`location:1`), choose **Explore county workforce**. The shortcut selects private employment as a starting point. It makes no determination about that cemetery’s ownership. In Albany County, NY, 2025 private cemetery and crematory employers reported four establishments, 67 average jobs and $3,635,185 in wages. Switch to funeral services for 18 establishments, 80 average jobs and $3,812,214 in wages. Compare the latter to 4,267 jobs statewide. Annual changes use the same area, ownership and industry.

Use a year button to inspect the four quarters. Each row lists employment in its first, second and third month. The green scale spans published months within the selection, so colors across different markets have different scales. Select **Largest job losses** with the United States and private funeral services in 2025. New York leads the comparable declines with 522 fewer jobs than in 2019. Select the state to inspect its counties. Jobs and pay rankings require published values. An establishment ranking can include rows with withheld wages.

| US private industry | Annual averages or totals | 2019 | 2025 |
|---|---|---:|---:|
| Funeral services | Establishments | 13,868 | 13,813 |
| | Jobs | 105,949 | 102,204 |
| | Wages | $4,129,660,786 | $5,062,420,946 |
| Cemeteries and crematories | Establishments | 4,416 | 4,458 |
| | Jobs | 29,737 | 31,578 |
| | Wages | $1,299,790,643 | $1,795,389,925 |

Public activity matters. Switch the cemetery industry to local government for 703 establishments and 2,525 jobs in 2025, then federal for 72 and 1,575. State government shows eight establishments with jobs and wages withheld. Never infer missing jobs by subtracting other rows. The private series alone excludes these public employers.

### Find places to check

From **Workforce**, choose **Compare 2025 private employers with listings**. This switches the year to 2025, sets ownership to private and compares all counties in the selected state or the US. Each row requires a positive annual average establishment count. Use the dropdown to compare either inventory or both. Choose a county to inspect its history and **View county records** to inspect individual records, including flagged ones.

| Industry | Positive employer counties | No screened Places listing | No OSM feature | Neither |
|---|---:|---:|---:|---:|
| Funeral services | 2,656 | 45 | 1,062 | 32 |
| Cemeteries and crematories | 1,387 | 863 | 0 | 0 |

Twenty-nine of the 32 funeral counties in the last column reported positive averages in all seven years. The 32 together had an estimated 5,365 resident deaths in the year ending June 2025. Sutter County, CA ranks first with 883. It has six broader candidates. A private employer may operate outside the consumer-facing categories used for the listing screen. A 2025 employer may also have changed or closed before the December 2026 inventories.

**Follow a gap through to the evidence.** The broader screen finds candidates in 22 of the 32 counties. The other ten all had positive establishment averages in every year. Their combined resident death estimate is 733. In **Neither source**, look for zeros in the **Broader** column. Select Clearwater County, ID, then **View county records**. Search for Pine Hills Funeral Chapel across all evidence. The Places record reports open status but a score of 0.35. It falls below both thresholds. The source can supply a name to verify even when the listing fails the screen. Nothing ties that listing to the employer in the payroll data.

| No broader listing either | County FIPS | Estimated resident deaths |
|---|---|---:|
| Rolette County, ND | 38079 | 163 |
| Clearwater County, ID | 16035 | 151 |
| Converse County, WY | 56009 | 137 |
| Polk County, NE | 31143 | 76 |
| Sheridan County, MT | 30091 | 52 |
| Franklin County, NE | 31061 | 45 |
| Clay County, GA | 13061 | 41 |
| Bennett County, SD | 46007 | 35 |
| Kiowa County, CO | 08061 | 19 |
| Wichita County, KS | 20203 | 14 |

The funeral comparison checks the [screened and broader Places rules](#compare-named-services) and the presence of an interior OpenStreetMap funeral home. The cemetery comparison combines screened cemetery and cremation-service listings and checks for either a mapped cemetery or crematorium. It includes historical cemeteries. A map feature in every positive cemetery county says little about the number of active operators. No identity link is implied. Deaths rank the areas by residence, independent of where care occurred.

This comparison uses a different denominator from **Check gaps**, which uses Census County Business Patterns for 2023. For instance, that series reports three funeral establishments in Sutter, while the 2025 QCEW average is one. Those two measurements cannot establish two closures. Even within one source, changes can reflect classification, reporting or geography.

### Measurement and disclosure

[BLS Quarterly Census of Employment and Wages](https://www.bls.gov/cew/additional-resources/open-data/csv-data-slices.htm) supplies 70 industry files totaling 28,059,995 bytes. The capture index SHA-256 is `fb99ee925731e1182e94f546fa96849548664b24319fa5900cc3e23354fc31b1`. The builder checks source 2.02, every input hash, slice identity and field layout. **Definitions and source files** gives the URL, modification header and digest for each selected file.

- Employment counts covered full-time and part-time jobs by place of work during the pay period containing the 12th. One person can hold multiple jobs. The counts give neither hours nor full-time equivalents. Wages are nominal, unadjusted dollars. BLS publishes weekly wage and annual pay per job directly. Dividing payroll by a rounded job count can produce a different number.
- The reader retains 167,125 of 197,865 rows. It excludes 25,625 metro rows, 3,175 territorial rows and 1,940 unallocated county rows. National and state benchmarks use published controls. County averages are rounded independently and need not sum to their state total.
- There are 33,425 combinations of area, year, industry and ownership with an annual record and four quarters. Across the five periods, 49,303 records are published, 117,228 carry `N` and 594 carry `-`. [BLS disclosure rules](https://www.bls.gov/cew/questions-and-answers.htm) allow establishment counts in `N` rows. The reader discards the other zero-filled fields. It treats `-` as unavailable, distinguishes missing rows and preserves published zeros. In 8,966 fully published combinations the twelve monthly job counts reconcile to the rounded annual average and quarterly wages sum exactly to annual payroll.
- In 2025 private funeral services, 489 of 3,144 counties disclose annual jobs, 2,178 withhold them and 477 have no row. For cemeteries and crematories the counts are 322, 1,074 and 1,748. A published quarter can be inspected independently even when the annual value is withheld.
- [Connecticut changed QCEW geography in 2024](https://www.bls.gov/cew/classifications/areas/area-guide.htm). The eight former counties and nine planning regions have distinct histories. The browser labels years outside each geography as **Other geography**. Compare statewide for a continuous series. The national denominator is 3,143 counties through 2023 and 3,144 thereafter.

### Reproduce the comparison

Use the verified variables at the top of this guide. `profile` returns all seven years with selected-year benchmarks, available annual differences, and the high and low months when all twelve are reported. Ownership codes are private `5`, local `3`, state `2` and federal `1`. `gaps` returns every qualifying county, including the exact years with positive averages. Screens are `all`, `unscreened`, `unmapped` and `neither`. Both commands accept US, a state abbreviation or a current five-digit FIPS. Only `profile` accepts a former Connecticut code.

```sh
python3 -IB scripts/us_workforce.py profile "$current" "$index" --area 36001 --industry 812220
python3 -IB scripts/us_workforce.py profile "$current" "$index" --area US --industry 812220 --owner 3
python3 -IB scripts/us_workforce.py profile "$current" "$index" --area 09001 --year 2019
python3 -IB scripts/us_workforce.py gaps "$current" "$index" --screen neither
python3 -IB scripts/us_network.py find "$current" "$index" --state ID --name "Pine Hills Funeral Chapel"
python3 -IB scripts/us_workforce.py gaps "$current" "$index" --industry 812220 --screen unscreened
```

## Service paths

**Service paths** follows a 2020 Census population center to a qualifying funeral listing and then to a cemetery or cremation listing. It tests whether another complete path exists if either marker disappears. Multiple nearby funeral listings can all depend on the same second stop. The atlas measures geographic alternatives. It has no evidence that a particular pair exchanges referrals or serves a particular family.

### Try a single loss

Select **Service paths**, leave the national defaults in place and choose **Advantage Cremation Care of Greater Cincinnati** under **Second services**. The map narrows to affected block groups. Rust means the center loses every path within the limits. Green means an alternative survives. The intact counts remain visible. Use **Restore** to return to the full map. Changing a setting also restores the network.

- The model assigns this Ohio marker centers representing **1,990,397 residents**. Of those, **1,750,510** lose every qualifying path and **239,887** retain one. Among the latter, 158,520 need a different funeral listing too. Those are simulated population weights. The listing's actual customers and operating role are unknown.
- Inspect center `391650319073` in Warren County, OH. The intact choice goes 1.8 miles to Shorten and Ryan Funeral Home Inc., then 11.6 miles to the Cincinnati listing. Replacing just the first marker leads to Mueller Funeral Home and the same second stop. Removing the Cincinnati marker instead changes both stops to Mueller Hicks Funeral Home & Crematory and Baker-hazel & Snider Funeral Home And Crematories. The legs are 7.7 and 23.2 miles.
- Click a name to open the source record. **Test loss in service paths** on an eligible record returns to a national scenario with that marker removed. Check the distance, border and other inventory settings because the dialog retains them. The **Counties** tab ranks residents by where they live, even if a path crosses a county line.

### What the alternatives mean

The default uses **19,726** [screened funeral listings](#compare-named-services), **10 miles** from center to provider and **25 miles** from provider to second stop, with state crossings allowed. The default second stop is one of **591** screened Places cremation listings containing `cremat` in its name, ignoring case. We added this screen after seeing names suggesting pet services and unrelated retail in the wider category. It will miss some brands. This is a sensitivity check on the same records, without independent validation. Even an explicit cremation name can belong to an intermediary.

Every resident belongs to exactly one of six groups. The counts below sum to 331,449,281. A backup means that at least one complete path remains after removing that marker, allowing both stops to change.

| Intact options at the center | Residents | What would break all paths |
|---|---:|---|
| No qualifying funeral listing in range | 9,851,040 | Already outside the first limit |
| Funeral listing nearby but no qualifying pair | 83,160,326 | Already outside the second limit for every possible first stop |
| One first and one second stop | 5,395,418 | Loss of either |
| One first stop with several second stops | 2,917,974 | Loss of the first stop |
| Several first stops sharing one second stop | 34,413,492 | Loss of the second stop |
| Backups at both stages | 195,711,031 | Neither single loss |

Of the **238,437,915** residents with a complete path, **42,726,884** depend on at least one irreplaceable marker. That total counts each resident once. Summing the two loss rankings would double count centers with just one of each. The [2025 resident death weights](#what-the-death-weights-mean) give 437,715.073 proportionally in exposed centers, with bounds of 65,058 to 1,656,826 across possible distributions within counties. These figures cover deaths from all causes and dispositions. They cannot estimate cremations sold or cases handled.

### Change one assumption

Each row changes one setting from the default. The last two columns refer only to residents with a complete path. The shared second stop column requires at least two viable first stops. A smaller exposed count can reflect more people starting without a path.

| Setting | Complete path | Shared second stop | Exposed to either single loss |
|---|---:|---:|---:|
| Default | 238,437,915 | 34,413,492 | 42,726,884 |
| First leg 5 miles | 214,475,181 | 28,283,855 | 52,138,983 |
| First leg 25 miles | 268,055,608 | 30,134,530 | 34,545,553 |
| Second leg 10 miles | 193,378,993 | 34,845,320 | 44,109,369 |
| Second leg 50 miles | 275,618,185 | 23,087,462 | 32,681,396 |
| Both stops in the origin state | 230,607,465 | 33,864,291 | 41,674,785 |
| Tracts instead of block groups | 238,605,861 | 34,523,611 | 42,903,496 |
| Broader funeral screen, 32,788 listings | 241,685,049 | 35,605,346 | 41,068,472 |
| Places cremation category, 794 listings | 253,591,040 | 29,542,990 | 38,354,097 |
| OSM crematorium, 199 markers | 186,811,400 | 65,800,565 | 73,470,509 |
| OSM cemetery, 186,786 markers | 321,582,878 | 20,608 | 14,722,028 |
| USGS cemetery, 187,790 markers | 321,598,241 | 0 | 14,716,783 |
| Places cemetery, 674 listings | 257,218,983 | 53,983,325 | 64,404,727 |

The wider cremation category adds 15,153,125 residents with a path. With the narrower screen, 14,610,334 residents have a default path crossing a state line, yet only 7,830,450 lose every path under the state restriction. The rest have in-state alternatives. Cemetery inventories answer different questions. A historical burial site can count as a marker without space for a new burial. Closely spaced records can represent one site. Neither high coverage nor multiple IDs establish independent operating capacity.

### Reproduce a path

Use the verified variables at the top of the guide and the Python environment below. The CLI defaults match the initial browser settings. `--area` selects US, a state abbreviation or current county FIPS. `--origin` adds one 12-digit block group or 11-digit tract in that selection without changing the totals. `--first` and `--second` accept miles greater than zero through 500. `--same-state` applies at both stops. `--start` accepts `ov_funeral` or `ov_extended`. The second-stop choices in table order are `ov_explicit` (default), `ov_cremation`, `crematorium`, `cemetery`, `usgs_cemetery` and `ov_cemetery`.

```sh
python3 -IB scripts/us_paths.py analyze "$current" "$index" --origin 391650319073 \
  --remove ov:6bca6f97-6bbd-4b4a-8d1e-b5ca138384df
python3 -IB scripts/us_paths.py analyze "$current" "$index" --area 36001 --end usgs_cemetery
python3 -IB scripts/us_paths.py analyze "$current" "$index" --area NY --start ov_extended \
  --end ov_cemetery --same-state --first 5 --second 10
python3 -IB scripts/us_paths.py analyze "$current" "$index" --level TR --end crematorium --same-state
```

[The builder](us_paths.py) stores each provider's nearest two distinct second stops in each inventory, nationally and within its state. Two suffice because any one removal leaves the other available if in range. The origin search must go further. It scans for the nearest **viable** first stop, then takes that provider's nearest endpoint. It can bypass many closer listings with no qualifying second stop. In the default scenario 10,299,705 residents bypass their nearest listing. This rule prioritizes the first leg over total distance. Both legs use the inclusive rounded-metre limits and observation ID tie rule described above.

For a first-stop loss, the next viable provider can reuse the original endpoint. For a second-stop loss, the search can keep the first provider or continue past any number of providers that all rely on the lost marker. The [offline browser](us_paths.html) searches a spatial tree and skips entire groups that can only reach the removed marker. The CLI expands the neighbor search until it finds both alternatives or runs out of candidates. Both rank the top 30 independent losses per stage by lost residents, then assigned residents, then ID. These calculations omit road networks, service times, capacity, contractual relationships, common ownership and simultaneous failures.

### Compare the same residents across inventories

The CLI's `--compare-end` keeps the same origins, first-stage inventory, radii and border policy. Within `comparison`, `left` is the original second-service inventory and `right` is the alternative. The two runs remain separate. A provider can reach a qualifying endpoint under one screen and fail the other.

```sh
python3 -IB scripts/us_paths.py analyze "$current" "$index" \
  --end cemetery --compare-end usgs_cemetery --second 5
python3 -IB scripts/us_paths.py analyze "$current" "$index" \
  --compare-end ov_cremation --remove ov:6bca6f97-6bbd-4b4a-8d1e-b5ca138384df
```

With a five-mile second leg, USGS gives **29,640** more residents a path than OSM. The national difference hides **421,118** residents whose result changes. Only OSM qualifies for 195,739 and only USGS for 225,379. Of the 321,013,789 with paths under both inventories, **2,704,713** switch their first stop. Inspect `comparison.counties["06073"]` for San Diego County, where 46,986 qualify only with USGS. At the default 25-mile second leg, all 15,363 residents who differ are in Monroe County, FL, and qualify only with USGS.

The Cincinnati example is especially sensitive to what qualifies as a cremation service. Of 1,750,510 residents losing a path under the name screen, **28,938** also lose it under the wider category. The remaining 1,721,572 have an alternative under the broader assumption. Across the country, the wider screen gives 15,664,078 residents with a shared second stop backups at both stages. Verifying those additional listings would materially change how we interpret the map.

Read `transitions` by row for the left screen and column for the right. It counts intact population in the six groups above. Within `totals` and each county, `both`, `neither`, `left_only` and `right_only` partition all residents. The other counts overlap. `different_provider` compares first stops where both paths exist. `same_dependency` counts residents for whom losing the same marker would break both paths, once even if either marker could do it. It tests marker IDs only. The three `lost_*` counts apply to the specific `--remove` choice and measure new losses relative to each inventory's own intact network. The removal must be eligible on the left. If the right inventory excludes it, the right network is unaffected.

To verify an installed edition without rebuilding, use the guide's pinned `index` and the environment below. `python3 -IB -Werror scripts/test_us_paths.py --verify "$current" "$index" --chrome` checks the installed files, paired results in both directions, national losses, Albany distances and offline interactions. The receipt is `target/test-logs/us-paths-verify.jsonl`.

## Road access

**Road access** compares a straight line with a trip over the mapped road network. Start at one populated 2020 Census center. Count the approach to the road, directed travel on connected roads and the approach from the road to the destination. Choose the least total distance. The direct and road choices can be different listings. This is an owner-only geographic experiment. It cannot establish driving instructions, legal access, travel time, use of a provider or an available service.

### Try it

1. Choose **Road access**. The first view uses block groups, screened Places funeral listings, residents of all 50 states and DC, a 10-mile total trip limit and up to 1 km **per approach**. Choose a distance bar to change the limit. The bars include all residents, including those at unresolved centers, in the denominator.
2. Select **Detour** under the map to highlight places where direct distance puts a listing in range but the shortest connected trip exceeds the limit. Select a point or enter a GEOID. **Direct** shows the closest marker in the inventory, even if it cannot connect to a road. **Nearest trip** and **Road backup** use different observation IDs. Click a name to inspect its record. An eligible record offers **Test loss by road**.
3. Select **Trace a trip** or use the **Trip examples** ranking. Green follows the measured path. The dashed line goes to the direct choice. Purple shows off-road approaches. Faint lines sample neighboring roads, with no implication about traffic or unshown streets. **All centers** returns to the map.
4. Open **How much do approaches matter?** The comparison tightens **both** approaches to 250 m at the same trip limit. A center too far from its road counts first. Further losses are centers that still attach but have no sufficiently close replacement for an excluded marker. A destination switch can leave coverage unchanged.
5. Choose **Single losses** to remove one listing. The map isolates its assigned centers and distinguishes those that retain coverage, lose coverage or already exceeded the limit. The intact totals remain visible. **Restore** reverses the loss. Changing a setting restores the intact network. A removal represents a missing marker. The roads stay open.
6. Under **What if centers skip service roads?**, choose **Map entry rules**. Highlight either group with coverage under one rule alone. Select a point to see both trips and the two approach distances. Change **Center entry** to **Skip service** to recalculate the whole view with that rule, including alternative destinations, losses and death weights.
7. Choose **Compare a second inventory** and select another source for the same service. **Map inventories** shows who is within the road limit under each source, both or neither. The four rows in the table compare the same residents by direct distance and by road. Either comparison map restores an intact network. The cards above the map still summarize the selected main inventory and entry rule.
8. Choose **Map all eight tests**. Select **Some pass** to find a place where a single assumption changes the answer. The four rows below the map pair each center entry rule with both approach limits. The two columns use the selected inventories. Choose a trip in a cell to inspect its destination. **All eight** means a trip fits under every combination, even if they lead to different markers.
9. Choose **Map backups** to see where a second marker is also in reach. **Always**, **Sometimes** and **Never** divide only the residents who have a trip in all eight tests. Everyone else stays visible under **Fewer than eight pass**. Each cell with a trip in range shows the distance to an in-range backup or identifies a sole marker. Choose a backup to inspect its record.
10. For the OSM and USGS cemetery comparison, choose **Map cemetery links**. It highlights centers with exactly one in-range marker in each of the eight tests. Select **Both links** or **No link** and inspect the two records. **Other centers** keeps the rest of the population visible.
11. Open **Why is there only one trip in range?** and choose **Map sole choices**. Select a reason in the legend or enter a GEOID. Choose **Remove nearest by road**, then **Map reasons for loss** to see who relies on that marker and why. Choose the button again to return to the three outcomes for affected centers. **Map sole choices** restores the intact network.

The selected GEOID follows you across inventories, distance limits and approach settings as long as it remains in scope. Switching to tracts changes the set of centers. A profile's loss button names the inventory it will use. It keeps your selected inventory if the listing qualifies and opens a national view with the current distance, resolution, approach and year settings.

### Three cases to investigate

- In **Socorro County, NM**, enter `350539781001` with the defaults and select **Inspect shape**. Daniels Family Funerals & Cremation - Socorro Chapel is closest under both measures. It is 8,626 m away directly. The modeled trip is 89,485 m, including a center approach of 875.509 m and a destination approach of 23.221 m. The 1,758 residents here count as a detour at 10 miles. Set the approach limit to 250 m. The origin no longer connects and the distance becomes unknown.
- In **Washington, DC**, inspect `110010056022`. With the default screen, the center attaches 11.364 m away to one-way service road 876023052. No directed path reaches a screened funeral listing. **Skip service** puts the same center on primary road 1314756421, 26.100 m away. The shortest trip becomes 4,149 m to Devol Funeral Home. This is a different entrance assumption. It does not establish which road residents actually use.
- To see an individual loss, select **Single losses** and choose **Leeward Funeral Home** in Honolulu County, HI. The default model assigns 392,275 residents to this marker. Of the 289,958 in range, 153,959 lose coverage and 135,999 retain it. Just 27,160 lose both direct and road coverage. Another 126,799 lose road coverage alone, and 42,472 lose direct coverage from centers already outside road range. These are simulations of a missing record, with no evidence of the listing's actual customers, market share or availability.

### How much changes at ten miles?

The table uses the same 238,437 block group centers, 331,449,281 residents and nearest local entry rule in every row. The first five columns of counts allow **1 km per approach**. The last column tightens both to **250 m**. Each inventory stands alone. Counts across rows overlap.

| Destination | Direct | Road | Detour | Unresolved nearby | One in road range | Road at 250 m |
|---|---:|---:|---:|---:|---:|---:|
| Places funeral, screened | 321,598,241 | 302,705,700 | 8,980,322 | 9,912,219 | 21,740,862 | 284,255,116 |
| Places funeral, broader | 325,384,444 | 308,352,823 | 6,907,435 | 10,124,186 | 13,044,114 | 288,628,222 |
| OSM funeral home | 270,613,384 | 240,580,707 | 22,085,991 | 7,946,686 | 50,017,047 | 230,640,485 |
| Places cremation, name screen | 150,462,449 | 124,285,251 | 21,335,919 | 4,841,279 | 53,045,123 | 122,415,083 |
| Places cremation, category | 169,354,680 | 140,728,056 | 23,220,367 | 5,406,257 | 56,418,473 | 138,380,752 |
| OSM crematorium | 77,966,149 | 49,377,365 | 26,471,471 | 2,117,313 | 37,619,690 | 48,633,059 |
| OSM cemetery | 330,645,476 | 317,886,940 | 2,082,114 | 10,676,422 | 6,840,343 | 294,127,141 |
| USGS cemetery | 330,833,547 | 318,281,158 | 1,819,624 | 10,732,765 | 5,003,332 | 294,492,120 |
| Places cemetery | 149,839,478 | 114,801,403 | 30,823,896 | 4,214,179 | 62,880,223 | 112,577,155 |

For screened Places funeral listings, **56,335,155** residents change nearest listing when switching from direct to road distance. Of these, 51,138,617 have a road trip within ten miles. Among 21,740,862 residents with only one listing in road range, **11,094,979** appear to have a backup under direct distance.

The gap between straight-line and road coverage is **18,892,541** residents. Only 8,980,322 have a measured trip past the limit. For the other 9,912,219 the model cannot resolve a trip from a center with a marker in direct range. If we hold every measured trip fixed and give **every** unresolved nearby center a qualifying trip, the total reaches 312,617,919. That calculation isolates missing paths. It says nothing about closures, duplicate records or unobserved entrances.

The 250 m approach limit removes 18,450,584 residents from the original 302,705,700 in road range. Most of that difference comes from the center approach (18,414,486). A further 36,098 lose every option within range because of the destination approach. Another 58,152 stay in range but change their assignment. These counts test the placement of representative centers and map markers.

### Does the road at the center matter?

The closest road to an abstract population center can be an alley on the wrong side of a block or a short road on a disconnected property. **Skip service** tests another interpretation of that center. It changes only the origin approach. It keeps the same roads for travel and the same approach at each destination. Both rules can make mistakes.

The four count columns below partition all residents for screened Places funeral listings at ten miles. Read across a row to compare rules for exactly the same centers. Moving between block groups and tracts changes the centers themselves.

| Centers | Approach limit | In range under both | Nearest local only | Skip service only | Neither |
|---|---:|---:|---:|---:|---:|
| Block groups | 1 km | 302,295,293 | 410,407 | 5,438,062 | 23,305,519 |
| Block groups | 250 m | 280,674,984 | 3,580,132 | 3,760,454 | 43,433,711 |
| Tracts | 1 km | 303,109,670 | 489,563 | 5,326,263 | 22,523,785 |
| Tracts | 250 m | 278,730,340 | 3,827,905 | 3,566,772 | 45,324,264 |

With block groups and 1 km approaches, **5,354,622** of the 5,438,062 gains come from previously unresolved centers. Another 83,440 had a measured trip that was too long. In the other direction, 366,140 of the 410,407 losses become unresolved and 44,267 acquire a longer trip outside the limit. Among residents in range under both rules, **1,455,303** change nearest listing. These are changes in the evidence available to the model.

At 250 m the national coverage difference shrinks to **180,322** residents, even though **7,340,586** switch sides. The net effect reverses for tracts. An approach rule that raises a national total can still lose coverage at particular centers.

- In **Washington, DC**, 13 of the 15 block groups with no default path gain one within ten miles under **Skip service**, representing 15,915 residents. Another 12,291 residents keep a nearby trip but change listing. Inspect `110010056022` for the one-way example above.
- In **Etowah County, AL**, `010550106023` represents 1,007 residents. The same listing, Glencoe-Hokes Bluff Funeral Home, is 16,044 m away by way of a service road and 16,263 m by way of a residential road. This small change crosses the ten-mile limit.
- In **Mobile County, AL**, `010970037111` has an approach of 167.210 m and a trip of 4,371 m to Cottage Hill Memorial Funeral Home. The alternative approach reaches a residential road 183.690 m away on a separate network. The model can no longer establish a trip for these 1,549 residents.

### Which funeral listings have no nearby substitute?

Choose **Funeral · Places screened** at ten miles, then compare **Funeral · Places broader**. Choose **Map all eight tests** to cross the two listing screens, two entry rules and two approach limits. In the block group view 33,190,288 residents have a trip in some settings and 17,584,009 in none. Of those with no trip, distance rules out 12,798,793 and 4,785,216 have a nearby gap.

Now choose **Map backups**. The table looks at the residents with a trip under **every** setting. It asks whether the loss of one observation could take away the last qualifying trip. A substitute must be a different marker within the same distance limit. Comparing rows tests a different population geography.

| Centers | In range in all eight | Backup in all eight | Backup in some | Same sole marker in all eight |
|---|---:|---:|---:|---:|
| Block groups | 280,674,984 | 263,851,616 | 10,019,435 | 6,803,933 |
| Tracts | 278,730,340 | 262,735,565 | 9,631,990 | 6,362,785 |

The last column covers **5,495 block groups** in the first row and **1,796 tracts** in the second. For these two screens, every center without a backup in any setting also has the same sole marker throughout. Each center can depend on a different listing. The column sums many separate exposures.

- In **Bexar County, TX**, find `480291821051`. All eight tests give the 12,469 residents a 15,268 m trip to Porter Loring Mortuary West. The backup is 17,996 m away, outside ten miles. Inspect the marker, choose **Test loss by road** and check this center again. The listing's loss moves the center outside the limit.
- In **Clark County, NV**, find `320030058281`. For 9,551 residents the screened listing is 13,527 m away and the next option is 16,438 m away. The broader screen introduces The Dove Connection at 1,760 m and the original listing becomes a backup. Check what services that record actually represents before treating the difference as extra capacity. Both screens use the same underlying source.

The result changes substantially for cremation. Keep the ten-mile limit and compare the **name screen** and **category** within Places at block groups. Centers representing **121,614,616** residents have a trip in every test. Of these, 70,349,574 have a backup in every test, 11,805,936 in some and **39,459,106** depend on a single marker per center throughout. These last residents live in 27,300 block groups. In Los Angeles County, CA, `060372653011` has a 14,517 m trip to Smart Cremation and a second trip of 20,470 m under both screens. The listing alone cannot establish whether cremation occurs on site.

### Where the cemetery inventories disagree

Set **Cemetery · OSM**, one mile, nearest local and 1 km approaches. Compare with **Cemetery · USGS**. The rows below describe intact direct coverage at the same block groups. Read across to see where those residents end up by road.

| Direct coverage | Neither by road | OSM only | USGS only | Both by road |
|---|---:|---:|---:|---:|
| Neither | 182,293,512 | 0 | 0 | 0 |
| OSM only | 9,829,645 | 5,591,885 | 0 | 0 |
| USGS only | 11,251,382 | 0 | 7,613,970 | 0 |
| Both | 57,055,304 | 3,741,866 | 5,471,994 | 48,599,723 |

Only one inventory gives an in-range trip for **22,419,715** residents. OSM alone accounts for 9,333,751 and USGS alone for 13,085,964. For 45,193 of those residents the other inventory has no resolved trip. For the rest its shortest trip exceeds one mile. The largest disagreements by resident count occur in Los Angeles County, CA, Queens County, NY and Maricopa County, AZ. Even when both sources cover a center they can point to different sites. A historical marker says nothing about space for a new burial.

### Read all eight tests together

Keep the same two cemetery inventories and one-mile limit. Each center now has eight answers, one for each combination of inventory, entry rule and approach limit. Each resident counts once in the legend. The number of tests passed measures sensitivity to these choices. The tests share inputs and have no probability weights.

- **Too far** means no combination fits and distance rules them all out. For each inventory either the nearest direct marker is already too far away or both entry rules yield trips over the limit with 1 km approaches. Tightening the approaches to 250 m cannot restore coverage.
- **Nearby gap** means no combination fits, but at least one inventory has a direct marker in range and an unresolved 1 km approach or path under at least one entry rule. A missing trip does not establish how far someone would have to travel.
- **Some pass** includes one to seven successes. The text beside the inventory comparison reports how many residents switch between a trip in range and no confirmed trip in range when just one setting changes. For each switch the other two settings stay fixed. A resident can appear under several settings.
- **All eight** requires an in-range trip even at 250 m under either inventory and either entry rule. Check the individual choices before inferring that the same site matters in every case.

For centers in the last group, a backup in every test means the model can lose any one marker and still find a trip in range under each setting. A center can also have exactly one option in every test, yet depend on different markers. The common sole marker count requires the **same observation ID** in all eight. It can be positive when comparing two screens of the same inventory. It must be zero for OSM versus USGS because the IDs belong to separate systems. This test cannot identify an unobserved common owner, shared building or duplicate record.

### When two records may describe one cemetery

At one mile, **45,660,740** residents have a cemetery trip under both inventories, both entry rules and both approach limits. A second trip fits every time for 11,559,309 residents and sometimes for 7,386,312. That leaves **26,715,119** with exactly one option under each setting. The ID comparison above cannot tell us whether the OSM and USGS markers describe the same property.

Choose **Map cemetery links**. First check whether each source keeps the same marker across its four settings. For a stable pair, look for a shared Geographic Names Information System (GNIS) identifier and for the USGS point strictly inside the OSM cemetery polygon. The [network builder](us_network.py) stores those two observations separately. Of the 26,715,119 residents, **25,872,154** have a stable pair with at least one of the two links. The map never merges the records. Containment can reflect a larger site with several cemeteries, and the sources can share a history.

| One marker in each test | Block group residents | Tract residents | Block group to inspect |
|---|---:|---:|---|
| Both links | 13,116,354 | 13,313,722 | `250158204001` |
| GNIS only | 1,577,035 | 1,534,885 | `391650319073` |
| Inside only | 11,178,765 | 11,419,195 | `511076110262` |
| No link | 818,961 | 824,093 | `480291720062` |
| Pair changes | 24,004 | 20,657 | `181410112032` |
| **Total with one option throughout** | **26,715,119** | **27,112,552** | |

In Hampshire County, MA, `250158204001` represents 13,131 residents. Both markers are named **West Cemetery**. At the nearest local entry, the trip to the OSM marker is 1,462 m and the trip to the USGS marker is 1,491 m. Both links are present. Removing `osm:w:29908842` leaves the OSM backup 1,918 m away, outside one mile. The USGS trip to `nsd:6447738` stays intact because the experiment removes one record. A real closure could affect both.

For contrast, in Warren County, OH, `391650319073` gives **Gilbert Cemetery** and **Unity Cemetery**. The records share a GNIS identifier despite the name difference. In Bexar County, TX, the Padilla-Zimmerle records at `480291720062` are about 18 m apart, but neither link is recorded. A missing link leaves the question open. The comparison uses only the two direct links between the selected records, with no inference from names, proximity or chains of other records.

### What the six outcomes mean

| Outcome | What the model found |
|---|---|
| Within limit | The shortest road trip, including both approaches, fits. |
| Detour | The closest direct marker fits. A road trip exists but even the shortest exceeds the limit. |
| Beyond both | A trip exists and both distances exceed the limit. |
| No approach | The origin cannot reach an eligible road segment within the approach limit. |
| Isolated | The origin attaches. Ignoring all one-way rules still leaves no attached destination on those connected roads. |
| Direction | At least one destination shares the connected network. The directed graph has no path to any eligible destination. |

These six groups partition residents. **Unresolved nearby** is the portion of the last three groups within the direct limit. Add it to **Within by road** and **Detour past limit** to recover direct coverage. A missing path can reflect an island, an excluded ferry, a disconnected service road, a marker far inside a property, the edge of the extract or incomplete mapping. A path can also be too optimistic. A straight approach can cross water, tracks, a divided highway or a locked gate.

**One choice in range** counts residents who would lose coverage after removing their assigned marker. Summing these individual losses counts each such center once. A backup can be another record for the same site. The atlas has no evidence that a second ID guarantees independent capacity or ownership.

### Why is there only one trip in range?

The first trip works in all three cases below. **Map sole choices** uses the current inventory, entry rule and approach limit. It counts everyone with either two trips in range or no confirmed trip in range under **Other centers**. The separate **Map backups** comparison asks how often a second marker fits across eight sets of assumptions.

| Reason | What can be concluded | Screened Places funeral at 10 mi | OSM cemetery at 1 mi |
|---|---|---:|---:|
| Backup too far | A second marker has a measured trip beyond the limit. | 21,693,311 | 41,089,424 |
| Only marker on network | No other eligible marker attaches to these connected roads, even ignoring direction. | 47,551 | 121,244 |
| Blocked by direction | At least one other marker attaches to the same network. Following mapped directions leaves no path to any of them. | 0 | 4,163 |
| **One choice in range** | **Residents represented by the three groups** | **21,740,862** | **41,214,831** |

Both columns use block groups, **Nearest local** and 1 km per approach. Only the first row gives a distance to a backup. A missing path does not tell us how far a real trip would be.

- **Dukes County, MA.** Keep the default funeral settings. At `250072003004`, the center representing 2,514 residents has a 3,787 m trip to Chapman Funerals & Cremations. This is the only screened marker on the connected roads. Removing it leaves 16,109 residents in the county without a trip in range, all for that same reason.
- **Dallas County, TX.** Choose **Cemetery · OSM**, one mile and the national view. At `481130136302`, the first trip is 225 m to White Rock Garden of Memories. Remove it and choose **Map reasons for loss**. Of the 7,877 residents who lose coverage, 6,606 have a longer measured backup. The other 1,271 are represented by this center, where mapped directions prevent a second trip. **Already beyond** counts people assigned to the marker whose trip exceeded the limit before removal.

### Why the direct and road results differ

**What explains the detours?** partitions the residents who have a trip but exceed the limit by road alone. A long trip to the same listing and a short direct distance to a disconnected marker have different interpretations. The county and national CLI results include all five counts.

| Field | What happened to the nearest direct listing |
|---|---|
| `detour_same` | It also minimizes the trip by road. Both distances refer to the same marker. |
| `detour_backup` | It ranks second by road. Both retained trips are outside the limit. |
| `detour_unattached` | Its approach exceeds the cap or there is no eligible segment nearby. |
| `detour_separate` | The listing attaches to roads disconnected from the center's roads, even ignoring directions. |
| `detour_other` | It shares the connected network but falls outside the two retained choices. Its directed distance is unknown. |

**Where does a direct backup fall short?** compares exposure at the same centers. `exposed` counts one listing in road range, `exposed_direct` counts one in direct range and `exposed_both` counts one under both tests. Subtract the intersection from the road count for the residents whose apparent second choice disappears. This comparison uses the intact networks.

The same distinction matters after removing a particular marker. `lost_both` counts residents losing their last option under both tests. `lost_road_only` counts those losing their last road option but retaining a direct alternative. `lost_direct_only` counts residents who already lacked a confirmed trip within range before losing their sole direct choice. A road path can never be shorter than the direct distance to the same marker. Consequently a resident with a single direct option and road coverage must use that same option. The single-loss map displays assignments by road. The direct-only count can include residents outside that map.

### Reproduce a comparison

Use the pinned `current` and `index` above. These queries need only the Python standard library. They do not need the raw extract, the road shards, a server or an internet connection.

```sh
python3 -IB scripts/us_roads.py analyze "$current" "$index"
python3 -IB scripts/us_roads.py analyze "$current" "$index" --origin 350539781001
python3 -IB scripts/us_roads.py analyze "$current" "$index" --area DC --origin 110010056022 --entry no-service
python3 -IB scripts/us_roads.py analyze "$current" "$index" --area 01055 --origin 010550106023
python3 -IB scripts/us_roads.py analyze "$current" "$index" --area 01097 --origin 010970037111
python3 -IB scripts/us_roads.py analyze "$current" "$index" --area 25007 --origin 250072003004 \
  --remove ov:bf8befe4-26f5-4332-845c-87f9681ec929
python3 -IB scripts/us_roads.py analyze "$current" "$index" cemetery --miles 1 --origin 481130136302 \
  --remove osm:w:606479073
python3 -IB scripts/us_roads.py analyze "$current" "$index" --compare-role ov_extended --origin 480291821051 \
  --remove ov:659e01ef-c8da-472a-8c00-a9896180002e
python3 -IB scripts/us_roads.py analyze "$current" "$index" --compare-role ov_extended --origin 320030058281
python3 -IB scripts/us_roads.py analyze "$current" "$index" --compare-role ov_extended \
  --remove ov:0b0db69b-b8e5-4577-b8e0-d7ba8cc13e8d
python3 -IB scripts/us_roads.py analyze "$current" "$index" cemetery --compare-role usgs_cemetery --miles 1 \
  --origin 110010056022
python3 -IB scripts/us_roads.py analyze "$current" "$index" cemetery --compare-role usgs_cemetery --miles 1 \
  --area 25015 --origin 250158204001 --remove osm:w:29908842
python3 -IB scripts/us_roads.py analyze "$current" "$index" usgs_cemetery --compare-role cemetery --miles 1 \
  --level TR --origin 09001035400
python3 -IB scripts/us_roads.py analyze "$current" "$index" ov_explicit --compare-role ov_cremation \
  --origin 060372653011
python3 -IB scripts/us_roads.py analyze "$current" "$index" ov_funeral --area DC --miles 1 --cap 250
python3 -IB scripts/us_roads.py analyze "$current" "$index" cemetery --level TR --area CT --year 2021
python3 -IB scripts/us_roads.py analyze "$current" "$index" usgs_cemetery --area 12087 --miles 5
```

- Choose `ov_funeral`, `ov_extended` or `funeral_home` for screened Places, broader Places or OSM funeral markers. The other choices are `ov_explicit`, `ov_cremation`, `crematorium`, `cemetery`, `usgs_cemetery` and `ov_cemetery`, using the [same screens as Service paths](#what-the-alternatives-mean). This experiment measures a **single** trip from the center to the chosen service. Service paths retains its two straight-line legs.
- `--level BG` uses 238,437 populated block groups. `--level TR` uses 83,848 populated tracts. Each accounts for 331,449,281 residents. `--area` accepts `US`, a state abbreviation or a current five-digit reporting county, including Connecticut planning regions. It selects residents. Routes and destinations may cross boundaries. `--origin` inspects one 12-digit block group or 11-digit tract inside that selection without changing the denominator.
- `--miles` accepts a positive number through 500. `--cap` accepts 1000 or 250 metres. The trip limit applies to rounded metres, inclusively. `--year` from 2021 to 2025 changes only the [resident death weights](#what-the-death-weights-mean). The county bounds permit arbitrary within-county allocations. These are exposures to a geographic scenario, with no inference about actual disposition.
- `totals` and `counties` describe the intact network except for the fields tied to `--remove`. `changed` counts different nearest IDs among centers with any route. `cross_state` compares the origin and destination states, without inspecting intervening states. `road_m` and `extra_m` weight routed residents only. Extra distance compares the **two minima**, potentially to different destinations. `approach_comparison` pairs exactly the same centers under both caps.
- `--remove` takes an eligible observation ID. `affected` counts all centers' resident weights assigned to it, even beyond the limit. `lost` and `retained` partition the subset initially within road range. `after_within` and `after_direct` use each network's own backup. `top_losses` ranks 30 separate single-marker losses by residents lost, then residents within range, then ID. The county ranking uses residents with a measured detour, then unresolved nearby residents.
- In `totals` and each county, `exposed_beyond`, `exposed_isolated` and `exposed_direction` sum to `exposed`. For a removal, `lost_beyond`, `lost_isolated` and `lost_direction` sum to `lost`. When `origin.status` is `within`, `origin.backup_gap` gives the reason (`beyond`, `isolated` or `direction`) or null for a backup in range. Other statuses omit this field. `origin.backup` can give a measured trip even if it is too long.
- `--entry nearest` uses the closest eligible local road. `--entry no-service` excludes service roads **only at the population center**. Both include eligible service roads for travel and destination approaches. Each selects the closest eligible segment before testing connectivity. `origin.other_entry` reports the other rule at the same center. The atlas never picks the better of the two rules for a particular center.
- `entry_comparison.transitions` counts residents by the six outcomes, with nearest local on rows and skip service on columns. The order stays fixed when you switch the main rule. The totals and county rows partition residents into `nearest_only`, `street_only`, `both` and `neither`. `from_gap` and `to_gap` isolate changes in coverage involving an unresolved path. `changed_within` counts destination switches among residents in range under both. The `lost_*` counts compare the effects of the same removal on the two networks.
- `--compare-role` selects a second funeral, cremation or cemetery inventory in the same family. `comparison.direct_to_road` counts residents by direct coverage on rows and road coverage on columns. Both axes use `neither`, `left_only`, `right_only` and `both`. Left means your main inventory. A gap does not count as a trip. See `left_only_missing_right` and `right_only_missing_left` for the share of one-sided coverage with no resolved path on the other side. `same_first` and `same_sole` compare IDs among residents in range under both inventories. A removal must be eligible on the left and has no effect on the right if the right excludes it. The paired loss counts compare each inventory with its own intact network.
- `comparison.eight_tests` always uses the intact networks. Read `scenarios` for the settings and covered population in each run, `residents_by_tests_passed` for the counts from zero through eight and `origin` for one center's eight trips. In `totals` and `counties`, the four legend groups are `none_distance`, `none_gap`, `some` and `all`. The overlapping counts `by_inventory`, `by_entry` and `by_cap` each require at least one change in coverage when that setting alone changes.
- Within `all`, `backed_none`, `backed_some` and `backed_all` partition residents by the presence of an in-range second ID. `same_sole` is a subset of `backed_none`. Each origin result gives the second trip in `backup` when one exists, even beyond the limit. Check `backed` for whether it fits.
- Only the OSM and USGS cemetery pair adds `comparison.eight_tests.sole_evidence`. Read `totals` or `counties` for the five groups above. Their sum equals `backed_none` within each geography. `origin` gives the selected center's group or null outside this subset. Swapping the inventory order leaves the evidence counts unchanged.

### Road evidence and assumptions

[The extractor](us_road_graph.py) reads the same dated Geofabrik US extract used for the facility layer. It requires the exact 12,339,419,360 bytes and SHA-256 in [us_osm.py](us_osm.py) before parsing. It keeps the PBF in RAM and emits only projected road geometry, IDs, class and direction flags in the owner-only `L-ODBL` directory. This separate experimental projection grants no new source or capability admission.

The pinned projection has 242 files of road data totaling 4,184,497,972 bytes. Of 218,983,690 candidate segments, 663,708 touch restricted nodes and are cut. The surviving 218,319,982 segments fall into the following groups. Each count refers to the portion between two consecutive OSM nodes. The same physical street can have many segments or separate mapped carriageways.

| Direction in the original way | Segments |
|---|---:|
| Both directions | 197,983,701 |
| Forward only | 20,308,242 |
| Reverse only | 28,039 |

The surviving segments span **9,273,814 km** when counted once per mapped segment, regardless of direction. The road policy allows approaches to 209,943,293 segments and excludes 8,376,689 from approaches. An independent haversine calculation found 22 segments with coincident ends, including 21 in the first group. The model excludes them from the attachment search, leaving **209,943,272** candidate segments. Each still carries its original connectivity. The analysis checks 737,107 locations, comprising 238,437 block groups, 83,848 tracts and 414,822 distinct destination records across overlapping inventories.

The routing graph has **36,941,939 vertices and 88,130,318 directed arcs** after adding the attachment points and contracting intermediate shape nodes. Ignoring direction, 11,740 separate connected components contain at least one center or destination under either entry rule. The largest has 35,219,445 vertices. A center and a marker in that component still need a directed path and two admissible approaches.

| Approach cap | Block groups without an approach | Residents there | Tracts without an approach | Residents there | Attached destination records |
|---|---:|---:|---:|---:|---:|
| 1,000 m | 1,671 | 1,839,680 | 843 | 2,374,095 | 412,029 |
| 250 m | 21,832 | 27,538,920 | 8,882 | 31,008,078 | 384,660 |

The two center resolutions each cover the same national population. Do not add their counts. With the nearest local rule and 1 km approaches, 162,740 block groups attach to a residential road. Another 38,829 block groups and 14,389 tracts attach to a service road. The alternative rule repeats the search at these 53,218 locations. These classifications come from the nearest selected map segments. They say nothing about the road a particular resident actually uses.

- Eligible local classes are residential, unclassified, living street, tertiary, secondary, primary and service. Service includes only unspecified service roads and alleys. Motorways, trunks and motorway through tertiary links carry trips but cannot accept an approach. Sections tagged as motor roads or expressways also exclude approaches. Paths, tracks, driveways, parking aisles, ferries and areas are excluded.
- The screen checks [access tags](https://wiki.openstreetmap.org/wiki/Key:access) from motorcar through motor vehicle, vehicle and general access. Within each type, a directional value takes precedence. An explicit value must be yes, permissive, designated, official or public. The model omits conditional restrictions, impassable surfaces, fords and inactive or construction ways. At blocked nodes it omits both adjacent segments. It never joins the surviving ends across the cut.
- The [one-way screen](https://wiki.openstreetmap.org/wiki/Key:oneway) accepts forward, reverse and two-way tags, with mode-specific overrides. Motorways and roundabouts default to forward unless overridden. Other eligible ways default to two-way. Unknown direction values exclude the way. Shared OSM node IDs create junctions. A crossing in latitude and longitude alone creates none. The static screen omits turn restrictions, temporary closures, vehicle dimensions, speeds and schedules. [Extract boundaries](https://download.geofabrik.de/technical.html) need not coincide with state or national borders.

[The distance engine](us_road_routes.py) searches for the closest point on a minor great-circle segment, including endpoints, on a sphere of radius 6,371,008.8 m. It uses a spatial index of segment midpoints. The triangle inequality guarantees that a competing midpoint can be no farther than the best gap plus half its segment length. Searching by length bands keeps long segments in contention. Equal micrometre gaps use ascending way ID and then segment position. Each entry rule allows only one nearest attachment. Only a center whose first choice is a service road can change. The engine repeats the search for those centers with the service class excluded from approaches. It adds both positions to the same graph without a shortcut between them.

Each attachment splits the original segment in order. A trip along a one-way segment can only use the permitted direction, even between two interior attachments. Intermediate shape nodes collapse into summed arc costs. Every original segment contributes its spherical length rounded to the nearest micrometre. The destination approach seeds a reverse multi-source shortest-path search. At every junction it retains the first two **distinct** destination IDs by distance, then ID. Any third ID is also behind those two on every incoming edge. The origin approach is added once.

The search compares approach limits and ranks trips in integer micrometres. To preserve the inclusive cap test, the stored approach lengths round **up** to millimetres. Trip totals round to the nearest metre, with half metres rounding up. Two markers displaying the same metres can therefore have different ranks before the ID tie rule applies. Adding the separately displayed road and approach lengths can differ slightly from the rounded total. This precision makes the calculation repeatable. It says nothing about the accuracy of the coordinates.

The 250 m limit can exclude both of the closest listings and make a third listing the winner. The engine therefore keeps two independent pairs of choices in one traversal. A listing eligible under the stricter limit continues until two better strict choices exclude it. Those choices also beat it under the more permissive limit. A long-approach listing competes for the 1 km pair alone. Tests compare the joint search with two separate searches, including every directed graph on three vertices with four listings and every subset eligible at 250 m.

The [offline view](us_roads.html) stores the measured pairs, the changes at 250 m, attachment evidence and selected trip shapes. State examples maximize resident count times extra distance among centers at most 10 miles directly and 100 miles by road with 1 km approaches. They illustrate large discrepancies and have no sampling interpretation. A shape follows the chosen arcs back to its destination. Its direction, continuity and length are checked before display simplification. The road data and the UI give no turn-by-turn instructions.

## Service journeys

**Service journeys** tests whether both legs of a trip fit over mapped roads. Open it from the [current atlas](#open-the-current-edition). Choose a 2020 Census population center, a funeral listing and a second stop for cremation or burial. The national default has 31,195,407 qualifying combinations. Centers representing **214,009,524 residents** have at least one. A single listing loss can break every combination for 44,057,765 of them. Across all the individual county tests, 136,922,037 could lose every combination in at least one of those tests. Each of these counts weights a center by its entire population.

[Road access](#road-access) measures one trip. [Service paths](#service-paths) tests two straight lines. Here the same funeral listing must be reachable from the center and have an onward road trip to a qualifying second listing. These are geographic possibilities. They provide no evidence of actual referrals, availability, licensed activity, prices, capacity or personal choices. A name can describe an intermediary, several names can describe one site, and a missing listing can hide a real option.

| I want to investigate | Where to start | What to check |
|---|---|---|
| Whether two trips fit | [Try four cases](#try-four-cases) and [check the rules](#what-qualifies) | The funeral listing must work on both legs. |
| Why an estimate changed | [Compare the same residents](#follow-the-same-residents-across-scenarios) | The same national total can hide losses and gains at different centers. |
| How many backups are distinct | [Count independent pairs](#how-many-alternatives-are-independent) and [measure separation](#how-close-are-the-backups) | Distinct IDs can share a site. |
| What happens if a region loses several listings | [Remove a county](#what-if-a-county-loses-all-its-listings) or [a fixed circle](#try-a-single-fixed-circle) | Distinguish the residence of a person from the location of a listing. |
| Whether alternatives share a road | [Inspect one route](#inspect-a-road-closure) and [test the whole population](#who-depends-on-the-same-roads) | A lost backup can leave the preferred journey intact. |
| How two shocks interact | [Compare four cases](#four-comparisons-for-one-closure) and [replay 2025 weather](#when-two-stages-fail-together) | A suspension is a modeling assumption even when the weather observation is real. |
| Whether the estimate depends on the measurement | [Compare 16 settings](#which-residents-recur-across-assumptions) and [match both Census scales](#when-the-two-scales-disagree) | A tighter rule can hide losses by making a center ineligible before the disruption. |
| How many people could be reassigned | [Limit room at both stops](#how-much-can-both-stops-absorb) | Residents without a route cannot be helped by more room alone. |
| How to revisit the calculation | [Save an input link](#save-and-reopen-a-scenario), [use the CLI](#reproduce-a-service-journey) or [check the evidence](#verify-the-journey-evidence) | Confirm the edition before comparing results. |

### Try four cases

1. **Hillsborough County, FL** opens at `120570140071`. The center represents 11,002 residents. Three first stops yield eight complete pairs. Switch from **Nearest first** to **Shortest total**. A longer first trip saves 10.48 miles overall. Then [inspect a road closure](#inspect-a-road-closure).
2. Choose **Examples** and **OH · Six listings, one end**. At `391650319073`, six first stops all need the same second listing. Open **One minimum removal set** and **Test just this set**. All six pairs disappear. Remove the suspension and compare with the [straight-line result in Warren County](#try-a-single-loss). No qualifying road pair reaches the alternate second listing in that example. Click a listing name to examine the source evidence.
3. Choose **PA · Both stages fail together**. At `420912010042`, in Montgomery County, 84 combinations fit before the January 25 cold test. Switch **Apply shared losses to** between **Funeral only**, **Second only** and **Both stages**, applying each change. A journey survives either partial loss. No pair survives both.
4. Choose **CT · 250 m approaches and tracts**. The 2020 tract `09001035400` is assigned to planning region `09190`. Its 20 qualifying pairs use ten first and two second stops. The [Connecticut boundary crosswalk](#what-the-death-weights-mean) assigns the center to its current reporting geography. Taking the first five digits of that tract ID would put it in the former county.

**Examples** and **Reset** return to the defaults before applying a case. Select **Apply** after editing a field. **Residents of** narrows the origin population. **Remove county listings** suspends the service locations in one county, wherever their users live. **Origin state only** restricts the two listing addresses. The road path can still leave the state. **Widen area** returns from a county to a state and then to the nation. On a small screen, scroll within a wide table for the remaining columns.

### What qualifies

The default uses the [screened Places inventory](#compare-named-services) of 19,726 funeral listings and the [name screen](#what-the-alternatives-mean) of 591 cremation listings. Allow both state crossings, the nearest eligible local road at the center and up to 1,000 metres per approach. The limits are ten miles to the first listing and 25 miles onward. **Both legs** allows 45 miles by default, so it adds no restriction until reduced below the sum of the leg limits. Each experiment keeps everyone in the selected area in the denominator, including centers with no attachment.

- Each leg includes entry to the network, a directed shortest path and exit to the marker. At the funeral listing the trip goes in and comes back out. Its approach counts twice. An approach is an estimated straight segment. It does not establish a usable driveway, an entrance or lawful access.
- The two [entry rules](#does-the-road-at-the-center-matter) affect only the population center. Excluding service roads from approaches at a center can change which road it joins. Both rules still allow travel over eligible service roads. The 250 m option tightens all four approaches.
- Each leg is ranked in integer micrometres before rounding. Equal distances use ascending observation ID. Each leg rounds once to the nearest metre, with ties up. The inclusive distance limit is the whole-metre part of miles times 1,609.344. Test the sum of those two rounded leg costs against the combined limit.
- **Nearest viable first stop** takes the closest first listing that can complete the trip. **Shortest total** minimizes the sum over all qualifying pairs. An equal sum retains the earlier first-leg rank. In either case the chosen second listing is the nearest qualifying one from that first stop. Nearby first listings with no onward choice can therefore be bypassed.

Block groups and tracts are two views of the same 331,449,281 people. The 238,437 block groups and 83,848 tracts are populated 2020 Census units. The two scales give different answers because a population-weighted center represents a different area. Under the [death weighting assumptions](#what-the-death-weights-mean), the default coverage corresponds to 1,830,277.199 of the 2025 resident deaths if deaths follow population within each county. The county totals alone permit 16,542 to 2,223,547. Those wide bounds are a reason to keep the resident denominator visible.

### Which leg changes the answer?

The same distance limits admit **238,437,915** residents by straight lines and **214,009,524** by road. Test each leg by road separately, keeping the other direct, then require both by road. The four rows partition the difference of **24,428,391**. A loss can reflect a long detour or missing connectivity or approaches. The result cannot distinguish an impossible trip from incomplete map evidence.

| Road requirement sufficient to lose all options | Residents |
|---|---:|
| First leg alone, with the onward leg still possible by itself | 11,761,856 |
| Second leg alone, with the first leg still possible by itself | 7,207,887 |
| Either requirement by itself | 2,768,541 |
| Only the combination, because no common pair fits | 2,690,107 |

Among all centers, 28,743,581 residents lack a first trip in range. Another 88,696,176 have a first trip but no qualifying onward connection. The others have a complete pair. Of the latter, 10,039,108 bypass the closest reachable first listing, and 10,563,537 use at least one listing outside the state. Choosing by total distance instead of first distance shortens the trip for 137,585,342 residents by an average of 1.57 miles among those who save distance.

| Change to the default | Direct pair | Road pair | Road pair vulnerable to one listing loss |
|---|---:|---:|---:|
| None | 238,437,915 | 214,009,524 | 44,057,765 |
| Tracts | 238,605,861 | 214,510,576 | 44,174,573 |
| All approaches at most 250 m | 238,437,915 | 206,761,258 | 40,415,708 |
| Exclude service at the center | 238,437,915 | 218,061,585 | 44,759,279 |
| Both listings in origin state | 230,607,465 | 207,625,324 | 42,434,014 |
| Combined limit of 20 miles | 206,140,732 | 180,476,457 | 44,736,909 |
| First 15 miles and onward 30 miles | 259,443,128 | 236,998,391 | 39,253,201 |
| Wider funeral screen | 241,685,049 | 217,757,440 | 42,157,026 |
| All screened Places cremation listings | 253,591,040 | 229,004,180 | 42,337,314 |
| OpenStreetMap crematories | 186,811,400 | 142,785,909 | 76,536,127 |
| OpenStreetMap cemeteries | 321,582,878 | 302,546,324 | 21,781,975 |
| USGS cemeteries | 321,598,241 | 302,575,422 | 21,758,943 |
| Places cemeteries | 257,218,983 | 224,710,800 | 65,674,685 |

The last column includes only residents with a complete road pair. A smaller count can mean fewer people ever qualified. Changing from a cremation service to a cemetery changes the question. No weighting between dispositions is implied.

### Follow the same residents across scenarios

Select **Compare scenarios** to hold the current settings. Edit the trip or disruption and choose **Apply**. Both rules run at the same centers in the current area and resolution. **Replace reference** takes a new baseline. **Clear reference** returns to one view. The six outcomes are mutually exclusive. They use all surviving pairs after that scenario’s listing losses, with unlimited room.

- Hold the default. Under **Trip options**, switch **Center entry** to **Exclude service**. Centers representing 4,326,698 residents gain an option and 274,637 lose all options. Among those covered in both, 212,666,534 retain the chosen pair. Another 1,063,044 change their choice while sharing some qualifying pair. For 5,309, both settings work but the sets of qualifying pairs have no overlap. Choose **No common pair** on the map and inspect `480291619021` in Bexar County, TX.
- Try two rules with similar national totals. First set **Origin state only** and apply. Hold this reference. Now allow **Any state**, choose 250 m approaches and **Exclude service**. Coverage changes from 207,625,324 to 207,770,471. The net change of 145,147 conceals **8,826,992 losses and 8,972,139 gains**. This comparison changes three assumptions. Vary one at a time to isolate its effect.
- Two listings with equal names or coordinates still have distinct IDs. A common pair requires both IDs to agree. Changing the entry to the road can change the length even for that same pair. The shorter and longer comparisons include only centers with a usable pair under both rules.

### How many alternatives are independent?

| Viable combinations at a covered center | Residents | Which single loss removes every pair |
|---|---:|---|
| Exactly one first and one second stop | 6,649,210 | Either listing |
| One first, several second stops | 4,299,493 | First listing |
| Several first stops, one shared end | 33,109,062 | Second listing |
| At least two listings in each role | 169,951,759 | None |

The first three rows sum to **44,057,765**, counting a center with only one pair once. For example, under **Second stops** find **Star Cremation** in Marion County, IN. The default assigns it 1,757,709 residents. Removing that listing reroutes 105,311 and leaves 1,652,398 without a pair. This is a hypothetical change to the evidence. It says nothing about the business’s operations or market share.

To inspect a center, enter its GEOID. Browse its viable first stops and their onward choices. **Replace first** and **Replace end** seek the best pair without the corresponding selected marker. Both stops can change. Compare **First vs onward distance trade-offs** to see where a longer first leg buys a shorter second leg. Select a record name for the source, then use the browser’s back button to return.

[The model](us_journey_model.py) constructs a bipartite graph at the inspected center. Each first listing is linked to every second listing that fits both individual limits and the remaining combined budget. A maximum matching counts how many trips can coexist without sharing a listing ID. Alternating paths from unmatched first listings give a set of removals touching every edge. Its size must equal the matching size. This proves that fewer individual removals cannot destroy all options. Different minimum sets can exist. **Test just this set** replaces the prior disruptions with those removals. These trips can still share a road, a property, a company or a weather station.

### How close are the backups?

The funeral listing and its best substitute may be a few metres apart. They can even have the same coordinates. To see how much that matters, expand **How close are the backups?** Each covered center gets two separate tests. Center the first circle on its chosen funeral listing and the second circle on its chosen second stop. In each test suspend **all listings at both stages on or inside that circle**, keeping earlier disruptions in effect. Try every remaining pair under the same road and distance rules. No road closes and space is unlimited.

| Radius | Loss around first | Loss around second | Loss around at least one | Each circle suffices on its own | Loss despite individual backups |
|---|---:|---:|---:|---:|---:|
| 0 m | 10,980,667 | 39,763,277 | 44,082,282 | 6,661,662 | 24,517 |
| 100 m | 11,888,164 | 40,181,363 | 44,546,102 | 7,523,425 | 488,337 |
| 250 m | 12,330,569 | 40,182,656 | 44,625,278 | 7,887,947 | 567,513 |
| 1 km | 15,023,957 | 40,700,110 | 45,543,638 | 10,180,429 | 1,485,873 |
| 5 km | 28,524,370 | 45,959,226 | 53,252,039 | 21,231,557 | 9,194,274 |
| 10 km | 54,943,515 | 63,626,854 | 77,513,281 | 41,057,088 | 33,455,516 |
| 25 km | 213,976,346 | 190,462,752 | 213,990,663 | 190,448,435 | 169,932,898 |

These figures use 214,009,524 residents with a surviving default journey. Each column counts each resident once per radius. **With backups** subtracts the 44,057,765 residents who already depend on one listing. The other 169,951,759 can lose any one listing and keep a journey. Select a number in **At least one** or **With backups** to map that exposure by residence. Change **Test radius** to compare the same neighborhoods at another scale. These tests use different circle locations across centers. Adding their results would misstate the effect of one outage.

#### Try a single fixed circle

1. Reset, open **How close are the backups?** and select the 250 m example, block group `081230021051` in Weld County, CO. Its 5,543 residents have six pairs, including two that share no listing. The selected first stop is in Boulder County. The **Local outages** diagram plots the participating listings around that stop. Circles mark first stops and squares mark second stops. Orange marks are suspended. Points can coincide or fall outside the outer ring.
2. Choose **First · 250 m**, then **1 m short**. At 249 m one pair survives, from Ahlberg Funeral Chapel to All Veterans Funeral and Cremation. Apply the circle to the map. The same event now covers two funeral listings and one second stop nationwide. Of 534,932 residents assigned to a pair that breaks, **280,576** lose all options and **254,356** move to another pair.
3. Choose **Compare scenarios**, change the radius to 250 m and apply. A third funeral listing falls in the circle. Now **391,562** lose all options and **143,370** move to another pair. The change affects 110,986 residents who previously had a backup. At this center the circle around the selected second stop would need to reach **308 m** to break every pair.
4. Reset and inspect `120210104241` in Collier County, FL. Removing only its selected funeral listing reroutes 63,342 residents and leaves everyone previously covered with a pair. Instead, apply a **zero-metre** circle there. Two funeral listing IDs have exactly the same coordinates. Now 14,447 residents lose all options and 48,895 reroute. This does not establish whether the records describe the same business.

A fixed outage uses one center across the whole analysis. Select **Center a circle** at a listing or enter its ID under **Disruptions**. The center stays fixed when the service screen changes. Manual removals, the fixed circle, a county and the weather can overlap. The inventory reports each cause separately and counts the union once. The `overlap` count gives listings with multiple causes. For the original and replacement pairs, `origin.markers` gives the reasons in `suspended_by` and, with an active circle, `circle_distance_m`. **Apply shared losses to** limits the circle, county and weather together. Individually removed IDs always remain suspended while eligible. **Clear circle** removes only the circle. **Restore listings** removes all disruptions. If a circle is already active or shared losses apply to only one stage, the center panel still previews an additional two-stage loss. Clear the first circle and choose both stages before applying a new one from the panel.

[The radius calculation](us_journey_footprint.py) uses the spherical distance between listing coordinates on a sphere of radius 6,371,008.8 m. Round up to the first whole metre reaching the point. For each feasible pair take the **smaller** of its distances from the chosen center. The pair fails as soon as that nearer point is reached. Take the **largest** such value over all viable pairs to find the first radius at which no pair survives. The calculation records one last pair, breaking ties under the active priority, and counts all pairs that fail at the threshold. It also reports how far a loss restricted to just the first or just the second stage would need to reach. The aggregate sweep stops early when a pair survives 25 km. Inspection always computes the full threshold.

Only the two chosen locations are tested in this sweep. A circle elsewhere could have a different effect. The measured radii reflect the coordinates supplied by the sources. A one-metre change is a check on rounding and boundary inclusion. The data do not justify metre-level claims about properties, hazards or service interruptions.

### What if a county loses all its listings?

The [county calculation](us_journey_counties.py) tests all 3,144 service counties and equivalents one at a time. It removes both stages in that county while keeping the current screens, roads and existing listing suspensions. At the national defaults, 136,922,037 residents could lose every qualifying journey under at least one of these separate shocks. That includes **92,864,272** who can withstand the loss of any single listing. A service county can differ from the county where the trip starts.

Expand **What if a county loses all its listings?** Select a figure to map the residents counted in it. The table in this panel ranks the places where the shock occurs. Select a service county for the breakdown by residence. Search a county name or five-digit FIPS code to include counties unused by any chosen journey. On the main map, the **Counties** ranking always refers to residence.

- Of the 214,009,524 residents with a journey, **77,087,487** retain a journey after every single county test. Among the others, 17,933,326 depend on two counties in the sense that losing either would remove every pair. Each figure counts residents once. Adding the losses in the service table would count those 17,933,326 twice.
- **31,289,642** could lose their last pair because of a shock in another county. Of these, **4,661,699** could lose it because of a shock in a different state. Restricting both listings to the origin state makes the latter count zero. It also reduces coverage to 207,625,324, of whom 137,953,343 can lose every pair under at least one county shock.
- Rank by **From other counties**. Removing Harris County, TX (`48201`) leaves 6,048,274 residents without a pair, including 1,727,939 elsewhere. Fort Bend County contributes 766,149 and Montgomery County, TX contributes 534,701 to that outside total. These are exposures to the selected inventory, with no allowance for unlisted sites.
- Search **Allegheny County, PA** (`42003`). Of the 1,714,341 residents whose chosen pair uses at least one listing there, 516,376 reroute and 1,197,965 lose every pair. For 306,349 residents, all options disappear only when both stages go. Select the example `420034090013` and **Apply this county loss**. Before the shock there are 33 combinations. One loses just the first stop, five just the second and 27 both. The best trip measures 6,266 m intact, 21,115 m with only the county’s first stops removed, and 54,618 m with only its second stops removed. The last two alternatives cannot be combined into one surviving trip.

[The sweep](us_journey_counties.py) takes the selected surviving pair for each center. Any county absent from that pair leaves at least that option open. For each of the one or two relevant counties, scan all viable first listings. If the nearest second listing belongs to the county being removed, the best surviving transfer must be the nearest one outside the county. Check that transfer against the remaining distance budget. A separate test for a different listing ID distinguishes geographic dependence from single-listing dependence.

With the January 23 cold scenario below, 125,573,062 residents retain a pair. An additional county shock could remove all options for 97,832,404 of them. If the current controls already remove a county or restrict a shared shock to one stage, the table still measures the extra shock. Applying it to the main map requires those controls to be free. A county boundary is an administrative unit. A real outage can affect only one property or cross many county lines.

### Inspect a road closure

**Inspect roads and test a closure** opens the local road graph for a selected qualifying pair. Choose `roads.fdc` from the same `L-ODBL/CURRENT` directory when prompted. The browser reads the header and the compressed blocks it needs, verifies their hashes and keeps the selection for the open page. The precomputed journey comparisons and illustrations work without the road file. Inspecting streets, [testing a road loss across the map](#who-depends-on-the-same-roads) and carrying it into recovery require the file. Use [the full integrity check](#verify-before-using) before relying on the edition.

1. At the default Florida example, select **Nearest first**. The two legs measure 11,440 and 28,498 m. The onward leg retraces about 245 m of the same physical road spans in the opposite direction. A shared span counts once in the overlap figure. Separate lanes can look identical when zoomed out. The dashed approaches at the markers stay separate.
2. Search for way `763602322`. Select its ID to zoom to that part of the original journey. Check **Exclude**. The first leg grows to 13,393 m and the second stays at 28,498 m. The pair still fits at 41,891 m total. Select **Check every first stop** to compare it with other surviving pairs. The nearest viable first listing changes.
3. **Restore roads**. Search for `10978146` and exclude it instead. Neither leg of this exact pair now fits its limit. **Check every first stop** finds two of the three original first stops still viable. Lewers Funeral Home to AM Cremation & Funeral Care gives 13,223 + 26,707 = **39,930 m**. Southern Funeral Care to Affinity Direct Cremation Service gives 14,580 + 8,494 = **23,074 m**. Select a total to inspect that alternative. Comparing the nearer first listing with the shortest complete trip answers two different questions.

An OSM way is a mapped line made of consecutive segments. Checking an ID excludes **every directed arc of that way on both legs**, including pieces beyond the portion originally used. Several checks act together. The experiment fixes the original approach points and costs, even if an excluded way touches one. It does not search for a new driveway or infer the extent of a real closure. A missing leg means no path within its bound under this model. Another path may exist farther away.

[The road reader](us_journey_trace.py) first reconstructs both legs and checks the measured costs against the stored tables. With exclusions, it solves the same two bounded searches again. **Check every first stop** considers every originally feasible pair for the center, retaining listing suspensions. Removing arcs cannot make an initially out-of-range trip shorter. A reverse search from eligible ends finds the closest surviving transfer for each first listing. The first trip must fit its own limit and the remaining total budget. The table gives one best transfer per surviving first listing. The inspector changes only the selected center. Choose **Test across the map** to compare the same loss at every center in scope.

The illustrated cases in **Examples** select the greatest positive population times distance saved by a shorter total in each jurisdiction. Alaska and South Dakota have no positive example under these defaults. Forty-nine examples each contain two pairs and four measured legs. The view labels other connections as schematic until you open the road file. A faint backdrop samples nearby roads. [Road evidence and assumptions](#road-evidence-and-assumptions) describes access tags, direction, map boundaries and the missing turn, traffic and timing information. The graphic supplies no navigation instructions.

### Who depends on the same roads?

**Who depends on the same roads?** repeats a road exclusion for every center in the selected population. Start in [Service journeys](#service-journeys). In the road inspector, check one or more ways and choose **Test across the map**. Or open the panel directly, choose **Florida · backups**, select `roads.fdc` from `CURRENT` and press **Test roads**. The four named examples start from default settings. For your own test, apply the journey controls first, then enter one or more distinct OSM way IDs. Editing the inputs clears the previous results.

The panel has its own map and four comparisons. The rest of the chapter remains available with the original roads. To carry a completed road test into the capacity calculation, select [**Test limited room**](#can-displaced-residents-still-find-room). Select **Save this experiment** for a [link to the inputs](#save-and-reopen-a-scenario).

#### Four comparisons for one closure

In **Florida · backups**, the selected residential way `10978146` comprises nine physical spans covering about 625 m. Eighteen directed arcs become unavailable. At the selected center `120570140071`, five of the original eight pairs survive. The nearest viable funeral listing moves 1,783 m farther away, but the onward leg gets 1,791 m shorter. The chosen total falls from 39,938 to 39,930 m. Removing roads can make a *different* pair preferable. It cannot shorten the route between the same two stops.

Open **Which listing losses matter more now?** Find Lewers Funeral Home and select **Test**, or use **Florida · two losses**. The road loss and this listing suspension together give the following national results. The population is fixed at 331,449,281 across 238,437 block groups. The final column counts combinations of IDs at centers, with no population weighting.

| Experiment | Residents with a pair | Of these, residents who need one particular listing | Pairs |
|---|---:|---:|---:|
| No losses | 214,009,524 | 44,057,765 | 31,195,407 |
| Listing only | 214,009,524 | 44,127,993 | 31,195,299 |
| Roads only | 214,004,609 | 44,123,078 | 31,195,269 |
| Both | 213,934,381 | 44,075,004 | 31,195,161 |

The Florida road loss leaves **4,915 residents** with no qualifying pair and **70,228 more** with a pair that now requires Lewers. With that listing suspended as well, 75,143 lose all options. Select **Only together** and inspect `120570141192`. Its 5,766 residents have six combinations intact, three if only the listing is lost, three if only the road is lost and zero if both are lost. The surviving sets have no pair in common. These are stress tests of listed choices, with no information about a real closure or the operations of this business.

Two comparisons separate the causes of a lost journey.

- **What caused the whole loss?** Start with all intact journeys. For residents who lose every pair, determine whether the listing suspension alone suffices, the road exclusion alone suffices, either alone suffices, or only their combination suffices. These four exclusive groups sum to the total loss. The headline **Lose coverage** compares both with listings alone. It counts the second and fourth groups.
- **Which leg did the road change break?** Hold the listing suspensions fixed. Try the altered roads only on the first leg, then only on the second. At `120570141192`, either leg alone can now break every remaining trip. That is compatible with needing *both* the listing and the road loss in the first question.

#### Read the map and the tables

Choose **Origin county** and **Show centers** to filter the map and the table. The filters leave the totals unchanged. Find a GEOID among the changed rows or choose **Use main selection** to check a center even when it has no change. The map draws the excluded geometry and a sample of nearby roads. Use the table to reach coincident points. Open **Best remaining journey at each first stop** and click a total to follow the remeasured trip. **Independent pairs and one minimum removal set** shows how many pairs can avoid sharing a listing and one equally small set of listings that breaks them all.

- A changed row can have a different pair count, number of first stops, dependence on a listing, selected IDs or rounded distances in either comparison with the original roads. The display can miss a change of route with identical costs and choices. **Fewer viable pairs** includes loss of the last pair. **Lost independent backup** still has coverage but has newly become vulnerable to one listing loss. These categories overlap.
- **Which listing losses matter more now?** tries one further listing loss at a time. For each ID, the change in dependence equals **Only together** minus **Overlap**. The latter counts residents who needed that listing before the road change and now have no pair. Someone already reliant on a first stop can also become reliant on a second stop. Adding rows across IDs can count the same resident twice.
- **How do assignments move?** follows selected IDs. Departures include residents who lose coverage. At either stage, total arrivals minus total departures equals the negative of the incremental road loss. **Which origin counties change?** groups by residence. A listing can gain assignments from many counties.
- **Distance changes** compares chosen totals for people still covered. Extra and saved resident-metres weight each difference by the center population and keep the two directions separate. [Resident death weights](#what-the-death-weights-mean) use a third denominator. Under proportional allocation, the Florida road loss corresponds to 40.741 of the 2025 resident deaths. The county data by themselves allow 0 to 12,100. No one in this calculation is identified as having used either stop.

#### What changes the estimate?

Change one control at a time and rerun way `10978146` without any listing suspension. Each row starts from its own intact coverage. The longer leg limits change both distances together. Switching between block groups and tracts keeps the same US population, represented at different points.

| Rule | Initially covered | Lose last pair | Switch pair | Fewer pairs | Newly reliant on one listing |
|---|---:|---:|---:|---:|---:|
| Default | 214,009,524 | 4,915 | 45,403 | 139,588 | 70,228 |
| Shortest total | 214,009,524 | 4,915 | 18,370 | 139,588 | 70,228 |
| Tract centers | 214,510,576 | 1,553 | 60,745 | 146,805 | 62,115 |
| 250 m approaches | 206,761,258 | 4,915 | 32,904 | 123,451 | 65,093 |
| No service road at origin | 218,061,585 | 4,915 | 45,403 | 139,588 | 70,228 |
| 15 and 30 miles | 236,998,391 | 1,982 | 50,516 | 226,371 | 23,097 |
| 20 miles combined | 180,476,457 | 7,516 | 0 | 7,516 | 0 |

The choice rule changes who switches while leaving the set of possible pairs intact. The longer leg limits reduce outright losses but expose more residents to the loss of *some* options. A smaller loss count need not imply more independent routes.

**Ohio · detours** excludes ways `542874375` and `702324593` together. Under the defaults no one loses the last pair. Across 326 changed centers, 433,081 residents keep both listings and travel farther. Another 41,779 switch pairs. Altogether 471,681 travel farther and 3,179 travel less. There are 800,345,423 additional and 13,971,705 saved resident-metres. Start instead with the [January 23 cold scenario](#when-two-stages-fail-together). The same road change adds 198,705 same-pair detours and no switches or additional losses. Look at the pairs themselves to see why.

The Ohio roads alone eliminate **185** combinations of a center and two listings. The cold scenario already rules out **156** of those same combinations. Starting from the 6,712,209 pairs that survive the cold, the road exclusions remove 29 more. The 6,712,180 remaining pairs preserve at least one choice wherever the cold scenario left one. Centers representing **21,369 residents** still lose some of their choices. A count of people left completely without service options would miss that change.

#### Does closing the road act like losing one listing?

Start at `120570140071`. The initial trip uses Sun City Center Funeral Home. Follow the last two road spans of the first leg and the first two spans of the second leg. Both use service way `761417974` in opposite directions. The modeled approach to the listing is about 20.24 m. In the trace the gap is 20,238,421 micrometres. The approach table rounds up to 20.239 m to preserve the [inclusive distance test](#road-evidence-and-assumptions). Follow the service road to its connection with the excluded residential way.

**Removing way `10978146` cuts off one mapped entry.** With the way excluded, the part of the graph containing the listing has four vertices. Two spans connected it to the outside. Both run along the excluded way. No other listing, population center or alternate center entry attaches to those four vertices. Every trip through this funeral listing must cross that boundary on both legs.

Count those journeys directly in the intact distance tables. At default limits, 46 block groups with **139,588 residents** have three qualifying pairs each through that first stop. That accounts for all 138 lost pairs. Among those residents, 50,318 had this stop as their first choice. Of them, 30,659 move to Lewers, 14,744 to Southern Funeral Care and 4,915 lose the last pair. The remaining 89,270 keep their chosen pair but lose alternatives.

| Experiment paired with the same road loss | Pairs lost to road alone, safe from listing loss | Pairs lost to listing alone, safe from road loss | Pairs lost to either alone | Residents who need both shocks to lose coverage |
|---|---:|---:|---:|---:|
| Suspend Sun City Center | 0 | 0 | 138 | 0 |
| Suspend Lewers | 138 | 108 | 0 | 70,228 |

Here a pair means one combination of a center and two listing IDs. Each of the 138 combinations through Sun City Center depends on the road. Each of the 108 through Lewers survives the road change. That explains why joint loss is possible at a center even though a particular pair can never require both shocks to fail. Several pairs can break for different reasons.

**Repeat with Sun City Center suspended.** In every one of the 16 settings below, the way exclusion alone and the listing suspension alone leave exactly the same pairs. The preferred listings and rounded leg distances also agree. This is a property of the mapped access point and the chosen limits. It does not establish the location or condition of any actual entrance. To investigate locally, check the listing coordinates, whether the modeled service road is usable and whether there is another entrance. The graph holds the attachment fixed throughout. [Repeat the two tests](#repeat-the-measurement-choices).

#### Which residents recur across assumptions?

The [sensitivity calculation](us_journey_sensitivity.py) tests what happens when measurement choices vary **together**. Keep the Florida road exclusion and Lewers suspension fixed. At each scale, cross two approach limits, two center entry rules and two pairs of leg limits. The combined limit stays at 45 miles. Each row remeasures all trips affected by the road change under that rule and compares the four scenarios above. Use the same 2020 weights throughout. “Exclude service” changes where a center joins the road network. Service roads are still available for travel. The eight cases have no assigned probabilities.

The **Road** columns count residents who lose their last pair when only the road is removed. The **Joint** columns count those who lose their last pair only if *both* the road and listing are removed. A stricter distance rule can reduce the measured loss by taking away a journey even before the disruption. Check intact coverage when interpreting the result.

| Case | Approach | Entry at center | Miles | Block group road | Block group joint | Tract road | Tract joint |
|---|---:|---|---|---:|---:|---:|---:|
| 1 | 1,000 m | Nearest | 10 and 25 | 4,915 | 70,228 | 1,553 | 62,115 |
| 2 | 1,000 m | Nearest | 15 and 30 | 1,982 | 23,097 | 0 | 30,172 |
| 3 | 1,000 m | Exclude service | 10 and 25 | 4,915 | 70,228 | 3,616 | 62,115 |
| 4 | 1,000 m | Exclude service | 15 and 30 | 859 | 23,097 | 0 | 30,172 |
| 5 | 250 m | Nearest | 10 and 25 | 4,915 | 65,093 | 1,553 | 62,115 |
| 6 | 250 m | Nearest | 15 and 30 | 859 | 21,899 | 0 | 28,109 |
| 7 | 250 m | Exclude service | 10 and 25 | 4,915 | 65,093 | 1,553 | 62,115 |
| 8 | 250 m | Exclude service | 15 and 30 | 859 | 21,899 | 0 | 28,109 |

Compare cases 1 and 5. Tightening the approach limit to 250 m reduces the block-group joint loss by **5,135 residents**. All three centers that leave the count now fail the approach test **before** either shock. Nationally, the population with a qualifying trip on the intact map falls from 214,009,524 to 206,761,258. A smaller measured loss here reflects worse initial access.

| Block group in Hillsborough County | Residents | Distance to nearest road in the model | Road class |
|---|---:|---:|---|
| `120570140021` | 1,198 | 687.767 m | Service |
| `120570140113` | 1,497 | 370.679 m | Residential |
| `120570141212` | 2,440 | 303.797 m | Residential |

These are modeled straight approaches, rounded up to millimetres to preserve the two threshold tests. They do not describe the precision of the source coordinates or the way someone travels from home. To check a center, use `analyze` with its `--origin` and inspect `.origin.approach` first at the default, then with `--cap 250`.

Within each scale, match the GEOIDs. For residents with a joint-only loss at least once, count how often that happens. A resident contributes to just one column.

| Scale | 1 case | 2 | 3 | 4 | 5 | 6 | 7 | All 8 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Block groups | 0 | 3,937 | 0 | 51,814 | 0 | 0 | 0 | 18,188 |
| Tracts | 0 | 2,063 | 0 | 37,112 | 0 | 0 | 0 | 26,556 |

For block groups, **73,939 residents** have a joint-only loss in at least one case and **18,188** in all eight. Those are 32 and eight centers respectively, all in Hillsborough County. For tracts the corresponding populations are **65,731** and **26,556**. The same people are represented at both scales. Adding the two totals would count some residents twice.

Even the direction of the change can be misleading. Move from case 1 to case 2 at block-group centers. The joint-only count falls by 47,131. Of the original 70,228 residents, 19,386 remain in that category and 50,842 now have a replacement pair. Another 3,711 enter the category. At `120570139141` and `120570140031` the road loss alone was sufficient to cut access under case 1. The longer limits restore an option when the road alone is lost. That option disappears when Lewers is also suspended. Those residents still have no trip under the combined loss in either case.

#### When the two scales disagree

To compare the estimates, give each block group both its own result and the result at the parent tract center. The first 11 digits of the 12-digit block group GEOID identify the tract. Across the 238,437 populated block groups, every sum agrees with the population of its parent tract. All 83,848 populated tracts are accounted for. The origin county must also agree after the Connecticut crosswalk. The comparison counts each of the 331,449,281 residents once. It cannot place a person at a particular address.

| Florida losses | Block group only in case 1 | Tract only in case 1 | Both scales in case 1 | Any of 16 | All 16 |
|---|---:|---:|---:|---:|---:|
| Road alone | 3,362 | 0 | 1,553 | 6,897 | 0 |
| Only when both are lost | 10,271 | 2,158 | 59,957 | 76,002 | 18,188 |
| Additional loss when the road closes after the suspension | 11,475 | 0 | 63,668 | 77,125 | 19,741 |

The rows describe overlapping events. A **joint-only** loss is also a loss after suspending the listing. For this Florida test, the listing alone costs no one their last pair in any of the 16 cases. The last row therefore gives the entire loss under both shocks here. In other scenarios, the listing alone may already remove the last pair.

**Nine block groups representing 19,741 residents** lose coverage after the road change in all 16 settings. Eight of them, representing 18,188 residents, need both shocks every time. The remaining 1,553 residents also lose coverage in every setting, but the cause changes. No block group loses the last pair to the road alone in all 16. These results apply to the specified inventories and rule choices. They are a reason to inspect listings and road attachments locally before treating any one map as decisive. [Reproduce the comparison](#repeat-the-measurement-choices).

#### Two independent pairs share a road

The [border test](test_us_journey_borders.py) selects its example from intact trips. Look for centers with exactly two viable first listings, both out of state, and at least two pairs sharing no listing. Eight block groups representing 15,980 residents qualify. Take the largest population, breaking ties by GEOID. On the preferred first leg choose the way with the greatest total distance, breaking ties by smaller way ID.

Choose **Carolinas · shared road**. At `371190059261` in Mecklenburg County, NC, both first listings are in South Carolina. Four pairs fit. The two pairs with no common listing both use about 969 m of way `16676785`. Excluding it lengthens the chosen trip from 37,621 to 39,420 m. Two pairs remain, both through the same first stop. Across the four changed centers, **12,313 residents** have a detour, none lose the last pair and 4,828 lose their independent backup. With **Origin state only**, the selected center already has no pair.

Select **Test** for Palmetto Funeral Home under **Which listing losses matter more now?** This also suspends the remaining first listing. The listing alone costs 2,241 residents their last pair. The road alone costs zero. Together they cost 7,069. The extra 4,828 all come from the selected center. This illustrates shared road dependence among distinct listings. The example was selected to study border crossings and cannot estimate how typical that dependence is.

### When two stages fail together

Choose **Disruptions** for a date or **Explore 2025** for a full year. The latter starts with three cold days if no trigger is selected. Keep the two stages active. Compare **Peak loss** with **Peak joint loss** and select **Map this day**. A site’s details give its station, distance and readings. [Winter lab](#what-was-measured) describes which stations qualify, how cold runs and traces are handled and what remains unknown.

The weather record is observed. The listing suspensions are hypothetical. The default cold screen requires three consecutive daily highs at or below 0°C. The snow example uses at least 150 mm of snow depth on one day. The nearest retained station within 50 km is chosen separately for each element. A station can stand for many listings. **Keep unmeasured** treats missing evidence as insufficient to suspend a listing. **Withhold unmeasured** removes those uncertain listings as well. The difference is sensitivity to missing data, with no assigned probability.

| Default journeys under a 2025 trigger | Three cold days | 150 mm snow depth |
|---|---:|---:|
| Largest measured-trigger loss | January 23 | November 30 |
| Residents losing all options that day | 88,436,462 | 14,511,741 |
| Same date with unknowns withheld too | 96,856,079 | 34,877,293 |
| Residents reassigned that day under measured triggers | 9,005,754 | 3,991,386 |
| At least one loss during the year | 107,734,084 | 58,627,261 |
| At least one loss including unknowns | 126,540,927 | 123,123,456 |
| Resident-days lost under measured triggers | 1,405,968,103 | 461,085,725 |

On January 23 the measured cold trigger suspends 9,364 of the 19,726 first listings and 234 of the 591 second listings. Another 891 and 17, respectively, are unmeasured. Of 97,442,216 residents assigned to a pair that breaks, the 9,005,754 who can be reassigned still need room at both remaining stops. The largest combined-only effect occurs on January 25, when 1,076,232 lose every pair despite surviving either stage’s disruption by itself.

At the Montgomery County, PA center in the examples, 3,102 residents start with 16 first listings and seven second listings. Seven pairs can coexist without sharing a listing. Of the 84 possible pairs, the January 25 shock breaks 36 only at the first listing, six only at the second and 42 at both. Across the county 79,944 residents lose their last pair only under the joint disruption.

The year calculation gives each listing a set of available days. Intersect availability at both ends of each feasible pair. Union those intersections across alternatives. Comparing this result with the chosen pair’s days separates loss from reassignment. Removing a listing manually always applies. The stage selector governs weather, county and circular losses. Changing the death-weight year leaves the weather, 2020 centers and map vintage fixed.

### How much can both stops absorb?

**Test recovery** asks how many displaced resident equivalents could still reach both stops if each surviving listing had a limited allowance. Reset, choose **Explore 2025**, map the cold peak on January 23 and open **How many could recover if both stops have limited room?** Use 25% growth, zero extra per listing and Pennsylvania as **Focus within area**.

[The allocation](us_journey_capacity.py) first assigns the intact national journeys under the selected rule. Each surviving listing gets its original assigned population, plus the floor of the selected percentage of that population, plus a fixed reserve. Unbroken journeys across the US keep their places. A listing with no original assignments has no allowance unless you add reserve. At zero growth, a broken pair can still free room at its surviving stop.

The displaced population in the selected area competes for the remaining allowances. A center can split its residents among multiple pairs. The problem maximizes total recovery, with no travel penalty or preference for a particular place. A local run gives those displaced residents first claim on the remaining national room. Independent local runs cannot be summed. A resident equivalent is a unit in a counterfactual calculation. None of the allowances describes measured throughput, staffing, case counts or inventories of available spaces.

| Growth per listing | Cap first only | Cap second only | Cap both | Additional loss from both caps versus unlimited room | PA recovery at the same national maximum |
|---:|---:|---:|---:|---:|---:|
| 0% | 2,226,713 | 3,423,320 | 263,005 | 8,742,749 | 65,085–68,129 |
| 10% | 2,916,268 | 4,104,478 | 900,813 | 8,104,941 | 106,416–140,518 |
| 25% | 3,709,607 | 5,057,467 | 1,691,399 | 7,314,355 | 168,430–249,153 |
| 50% | 4,538,136 | 6,077,075 | 2,397,423 | 6,608,331 | 271,789–430,203 |
| 100% | 5,590,356 | 6,403,826 | 3,358,237 | 5,647,517 | 478,504–792,308 |

At 25%, the smaller of the two single-stage maxima overstates recovery by **2,018,208**. Available room has to line up along the same feasible routes. Of 9,005,754 residents with a geographic alternative, 1,691,399 can recover. Together with the 88,436,462 who have no geographic alternative, total scenario loss is 95,750,817.

The allocation groups centers with the same surviving first choices. Each unit must pass through a first listing’s remaining allowance and an eligible second listing’s allowance. The browser and CLI independently solve this integer flow. A feasible flow proves the result is attainable. A cut of the same value proves more is impossible. At 25% the cut consists of 459,666 at the origin groups, 797,988 at 166 first listings and 433,745 at six second listings. The three parts sum to 1,691,399. Other equally limiting cuts can exist.

The focused region’s highest allocation is the maximum it could get on its own. Its lowest is the total maximum less the maximum for everyone else. A partial optimum can be extended to a total optimum by augmenting paths without reducing flow entering the network from the already served groups. The range describes different allocations of a fixed maximum. It gives no claim to priority.

A binding combined mileage limit can leave two centers reaching the same first stop with different onward budgets. Merging their flows there could send one through an unavailable transfer. The capacity calculation therefore requires a combined limit at least as large as the two leg limits added together. The other journey calculations, including the county, radius and population road tests, accept a tighter budget.

#### Can displaced residents still find room?

**Test limited room** carries a completed population road test into the same national allocation. Check **Use road test** and the displayed way IDs. A surviving original assignment keeps its place even if the trip lengthens or a different pair has become preferable. Only residents whose original pair no longer fits are displaced. The coverage comparison counts everyone whose preferred pair changes. Those two counts can differ.

Keep the default choice rule and zero fixed reserve. All four rows below use national competition. “Reachable” counts displaced residents with at least one qualifying alternative. The next two columns show how many of them can simultaneously fit at both stops. The last column gives the shortfall one percentage point below the first sufficient increase.

| Experiment | Displaced | Reachable | Recovered at 10% | Recovered at 25% | First sufficient growth | Shortfall one point below |
|---|---:|---:|---:|---:|---:|---:|
| Florida road | 50,318 | 45,403 | 21,716 | 39,360 | 37% | 53 |
| Florida road and Lewers | 104,774 | 29,631 | 16,271 | 29,631 | 19% | 342 |
| Ohio roads | 41,779 | 41,779 | 32,004 | 41,779 | 14% | 171 |
| Carolina road and Palmetto | 76,362 | 69,293 | 38,917 | 69,293 | 25% | 1,474 |

For the Florida road alone, 4,915 have no route in range and 6,043 more cannot fit at 25% growth. The resulting loss is 10,958. At 36% the best feasible assignment recovers 45,350 of 45,403. At 37% the last 53 can also fit. Removing Lewers lowers the threshold to 19% because only 29,631 still have geographic alternatives. The other 75,143 residents remain outside the distance limits at every growth level in that example.

The threshold is the smallest whole percentage from 0 through 500 that accommodates **all geographically reachable displaced residents** under the selected reserve. Larger allowances cannot invalidate an existing allocation. The solver therefore searches between the last insufficient and the first sufficient increase, verifies the boundary and reports any shortfall there. Zero can mean nobody was displaced. A null threshold means even 500% left a shortage. This exercise cannot estimate staff availability, vehicle schedules, cremator throughput or open appointments.

### How do the service dates change access?

Open **What if the stops happen on different days?** in Service journeys. Choose **Try the January cold spell** to load the national default and the Wisconsin example. This example resets the main controls. For your own test, make changes on the map, select **Apply**, then set the dates and select **Replay the calendar**. The chart has its own arrival date. The main map keeps its single-day comparison.

The experiment starts from the **214,009,524 residents** with an intact geographic option. It compares three questions for each center on each complete arrival date.

1. **Same day.** Can both stops be used on arrival?
2. **Scheduled.** Can the first be used on arrival and the second exactly two calendar days later?
3. **Flexible.** Can the first move back by up to one day and the second by up to two more days? The two-day gap starts when the first stop actually takes place.

The gap can be 0–14 days and each wait 0–7 days. A wait allowance includes zero. For arrival `t`, the first date `d` runs from `t` through `t + first_wait`. The second date `e` runs from `d + lag` through `d + lag + second_wait`. The last possible second date must be in 2025. The defaults admit January 1 through December 26, or 360 complete arrival dates. The last five dates still count as potential **service** dates. Zero gap and zero waits reproduce the 365-day single-date comparison. There is no wrap into another weather year.

For every candidate, the same funeral listing has to connect the two legs. The first road trip and first listing must work on `d`. The onward road trip and second listing must work on `e`. Both leg limits and the actual combined cost still apply, even when only one leg takes a detour. A first listing open on Tuesday cannot borrow a different listing’s onward options. **Weekdays only** removes Saturdays and Sundays at the selected stages without moving the calendar forward automatically. Holidays, hours, staffing, transit time and real appointments are unknown.

#### January 23 at three different schedules

Use the default three-day cold trigger at both stages and keep unmeasured readings. On January 23, centers representing **88,436,462** residents lose every same-day option. Moving just the second stop to January 25 reopens an option for 10,772,903 and removes the last option for another 138,259. The scheduled loss is **77,801,818**. Both changes matter.

| Outcome among residents with no scheduled pair | Residents |
|---|---:|
| Only a first wait suffices on its own | 31,485,335 |
| Only a second wait suffices on its own | 478,945 |
| Either wait would suffice by itself | 1,225,815 |
| The solution needs both waits | 19,601 |
| No option even after both waits | 44,592,122 |

Each row counts a resident once. The first four recover 33,209,696 in total. Of those, 33,106,400 can finish one day late and 103,296 first regain an option two days late. The 136,207,706 who already had a scheduled pair can finish on time. A geographic option here says nothing about how many could use it on the same day.

Choose **Both waits required** to inspect block group `550939603003` in Pierce County, Wisconsin, population 3,236. Neither the January 23 same-day test nor the January 23 and 25 schedule works there. The first feasible finish uses January 24 and 27. The three daily highs at River Falls through January 23 are −21.7, −11.7 and −2.2 °C. January 24 is missing. Keeping that unknown admits the first stop. Withholding unknowns removes the entire flexible solution. Open **Check all 6 date combinations** to see pair counts, preferred listings and distance for each combination. The earliest finish wins, then the earlier first date, then the applied journey priority.

Across the US, withholding unknowns increases January 23 remaining loss from **44,592,122** to **51,687,267**. The difference of 7,095,145 measures sensitivity to unobserved weather. A known warm day rules out a cold spell even inside a partial window. The two policies bound this trigger screen only. The observations cannot tell us whether a business actually closed.

#### Which date looks worst?

The peak changes with the question. In the same replay the largest same-day loss is January 23. The largest scheduled loss is **89,661,529 on January 21**. Waiting moves the largest remaining loss to **49,920,885 on January 7**. Select the two peak buttons, click the chart or move the slider with the arrow keys. The teal and rust portions together give the scheduled loss. The line gives the same-day count.

Across the 360 arrival dates, 73,530,352 residents have at least one date without any option after waiting. Counting repeated days gives 1,400,502,181 same-day resident-days lost, 1,779,540,777 scheduled and 1,094,878,789 after waits. An annual count of resident-days can exceed the population. The gap can help on one date and hurt over the year.

**County comparisons, annual exposure and missing readings** ranks the first 100 matching reporting counties by remaining loss on the selected date. Search by name, state or FIPS. The CLI includes every county in scope. To estimate annual exposure, spread a reporting county’s annual all-cause death estimate uniformly over the included arrival dates. Within the county, first weight centers by population. Then allow the whole annual estimate to lie at the least or most exposed center, including centers already outside intact reach. This bounds the location assumption with a fixed center distribution over time. The 2025 proportional estimate after waits is 28,431.346, with bounds 410.808 to 53,855.486. These are annual weights applied to a hypothetical loss screen. The separate daily trial below uses integer arrivals.

#### When outages fall on different days

Choose **Florida · two losses** in the road experiment, select Florida as the origin state and apply. Use `roads.fdc` from this edition and **Test roads** for way `10978146`. In the calendar choose **Use road test**, with the Lewers listing loss limited to January 23 and the road exclusion limited to January 25. Enter the same day in both fields of each date range. Leave weather off. The guide link supplies the settings and still requires a local road test.

For January 23 arrivals, no Florida resident with an intact pair loses all same-day options. With the two-day gap, **75,143** lose all options on the planned dates. One loss affects the first appointment and the other affects the trip on the second date. They never have to occur on the same date. At `120570141192` the same-day test has three pairs, the scheduled test has zero, and the earliest alternative finishes January 26. Either waiting allowance alone restores a path for all 75,143. Compare this with the [simultaneous closure](#four-comparisons-for-one-closure).

A listing window applies to the combined individual, county and circle suspensions. The stage control applies to county, circle and weather losses. Individual removals always affect their own listings. A road window applies to all ways from the verified road test. Both windows are inclusive and default to all dates. The station tests and weekday rule continue outside those ranges. The map’s single-date screen and the undated road and room experiments keep their original assumptions.

### Who can fit into the same dates?

In **Synthetic arrivals · daily room**, set arrival to January 21, intake to seven days, annual growth to 25%, extra slots to zero and starting seed to 1. Use the national three-day cold experiment described above. Select **Test daily slots**. The cohort includes January 21 through January 27. The last possible service date is February 1.

Each arrival is one **synthetic unit**. The 2025 county estimates sum to 3,101,603. Under the selected geography 1,830,270 of the annual synthetic units have an intact pair. The seven intake days contain 59,339 arrivals, 35,036 with intact bookings. Of these, 25,502 keep their appointments and 9,534 must find another pair or go unserved by this model. The remaining 24,303 arrivals started outside intact coverage and never enter the recovery calculation.

| Extra wait allowed | With a geographic path | No path | No path with room | Lost to competition | Recovered | Still displaced |
|---|---:|---:|---:|---:|---:|---:|
| Neither | 2,047 | 7,487 | 713 | 742 | 592 | 8,942 |
| First only | 4,959 | 4,575 | 1,297 | 2,406 | 1,256 | 8,278 |
| Second only | 3,564 | 5,970 | 756 | 822 | 1,986 | 7,548 |
| Both | 5,905 | 3,629 | 1,131 | 2,111 | 2,663 | 6,871 |

All four rows use exactly the same arrivals, disruptions and original bookings. A first wait restores more geographic options than a second wait here, yet a second wait fits more arrivals into the available slots. **Both** adds 2,071 recoveries over fixed dates. The 1,131 in the fourth column have no journey with positive room at both stops before any replacement work is booked. Among the 4,774 that do, shared slots leave a further 2,111 without room. The model maximizes completed journeys. It does not assign priority to particular arrivals or minimize waits or miles.

Read **Which arrivals use each service day?** across a row to see how an arrival date spreads across service dates. Read down a column to find dates shared by several cohorts. Switch between first and second stops and between the four allowances. The detailed timetable gives both dates and the delay for each group of recovered arrivals. Every count belongs to one feasible maximum. Other maxima may have different peaks and timetables.

#### Where the slots come from

The trial uses the selected annual county death estimates across all causes and dispositions. It does not estimate a cremation rate, actual funeral business or demand observed at a listing.

- **Arrivals.** Within each reporting county, apportion its annual estimate to centers by population in stored order. Round cumulative quotas with one seeded offset. Each center is within one unit of its proportional share and each county balances exactly. The Connecticut crosswalk uses reporting areas. A seeded counter then places each whole unit on one of 365 dates. The same county, year and seed have the same daily totals across center scales, areas, travel screens and disruptions.
- **Existing work.** Assign each covered unit to its intact preferred pair on arrival and after the planned gap. Use the full-year intact assignments as the annual base at each stage. Keep all bookings outside the competing area and intake dates reserved. Within the pool keep every pair still feasible on both dates, including pairs that only take a detour. A disrupted booking releases its two original slots together. Released room at an ineligible listing or on a closed date cannot be used.
- **Growth.** At each listing, round its annual base times the requested growth percentage down to whole units. Start on a listing-specific date and advance by 64 days modulo 365 for every extra slot. This traverses every date before repeating. A larger percentage preserves every slot already added on every date. The annual base only sizes this synthetic allowance. The year-end limit on intake still applies.
- **Daily reserve.** Add the fixed extra to every eligible listing on every service date, including listings with no original assignments. The three possible sources of room are a released booking, annual growth and the daily reserve. Unused slots expire. Setting the daily extra to one in the national trial raises recovery from 2,663 to **5,474** with the same arrivals and geographic options.

The allocation connects arrivals to eligible first listings on specific dates, splits each first listing and date into an inlet and outlet with finite room, then connects to eligible second listings on specific dates. A single second-stage limit serves all incoming assignments on that date. Two cohorts that can use the same first date may compete even if they arrived on different dates. A listing eligible at both stages has distinct stage allowances. The inputs contain no evidence about staff or equipment shared across stages, duplicate listings or physical properties.

**Why require a nonbinding combined limit?** After two arrivals enter the same first listing on the same date, they must be able to use the same onward choices. A tighter joint mileage limit can make one second leg legal for just one arrival. The daily trial refuses that setting. The calendar can still answer it because it keeps the distance left after each first leg. A trial above five million network links also stops explicitly. Shorten the intake or narrow the trip screen.

#### Who gets the available room?

Set the state to Pennsylvania and apply. Select **Entire US** under **Competing origins**. Pennsylvania has 2,600 synthetic arrivals, 1,925 intact bookings and 1,145 displaced. Of those displaced, 803 have a geographic option with both waits. The national maximum stays at 2,663. Among all allocations attaining that maximum, **394 to 410** displaced Pennsylvania arrivals can recover. The timetable shows one allocation within the range. Use **Recovered in** to inspect only the state’s share.

Switch to **Selected area** and run the trial again. **409** recover in Pennsylvania. This second experiment holds the rest of the country’s bookings in place, so other states neither release broken bookings nor compete for replacements. A local maximum can lie below the high end of the national range because the available room changes with the pool.

For each maximum, the solver checks integer flow conservation and finds a cut of equal size. Every completed assignment must use at least one constrained resource crossing that cut. In the national trial, **1,301 arrivals + 1,269 first slots + 93 second slots = 2,663**. This proves the upper bound for this model. It does not uniquely identify what to expand. To obtain the area extremes, maximize recovery for the area alone and for the remainder alone on the same released-slot network. Either solution can be extended to a total maximum by augmenting paths without canceling its source flow. The area maximum gives the upper bound. Subtracting the remainder maximum from the total gives the lower bound. The independent test also fixes the national total and optimizes the area count directly in both directions.

#### How sensitive is the result to the seed?

Choose three consecutive seeds starting at 1. The first produces the detailed trial. Every row repeats the entire experiment, including population rounding, daily draws, retained work and released slots.

| Seed | US arrivals | Intact | Displaced | Recovered on schedule | Recovered with both waits |
|---:|---:|---:|---:|---:|---:|
| 1 | 59,339 | 35,036 | 9,534 | 592 | 2,663 |
| 2 | 59,538 | 34,990 | 9,630 | 569 | 2,613 |
| 3 | 59,716 | 35,388 | 9,649 | 578 | 2,666 |

The seeds are reproducible sensitivity checks. They provide no confidence interval or forecast. The intake can run 1–14 days. Growth ranges from 0% to 500% and daily extras from 0 to 1,000. Use 1–32 consecutive seeds within the unsigned 32-bit range. No service assignment uses an incomplete year-end window.

#### Reproduce the dated experiments

Use the verified `current` and `index` from the [opening check](#verify-before-using). The calendar uses the selected arrival for the detailed witness and tests every complete arrival date. The slot command uses that date as the first intake day. Add `--withhold-unknown` to a weather test to require measured clear conditions.

```sh
journey=scripts/us_journeys.py
python3 -IB "$journey" timing "$current" "$index" --arrival 2025-01-23 \
  --cold-days 3 --origin 550939603003 |
  jq '{period,totals,selected,peak,grid:.origin.grid,earliest:.origin.earliest}'
python3 -IB "$journey" timing "$current" "$index" --area FL --arrival 2025-01-23 \
  --origin 120570141192 --remove ov:8d48a802-d74a-4c2e-a385-9c8ad40c93a2 \
  --site-window 2025-01-23 2025-01-23 --avoid-way 10978146 \
  --road-window 2025-01-25 2025-01-25 |
  jq '{selected,grid:.origin.grid,original:.origin.incumbent}'
python3 -IB "$journey" slots "$current" "$index" --arrival 2025-01-21 \
  --cold-days 3 --lag 2 --first-wait 1 --second-wait 2 \
  --days 7 --growth 25 --reserve 0 --seed 1 --replays 3 |
  jq '{totals,replays,both:.scenarios.both}'
python3 -IB "$journey" slots "$current" "$index" --area PA --national \
  --arrival 2025-01-21 --cold-days 3 |
  jq '{totals,range:.scenarios.both.area,cut:.scenarios.both.cut}'
```

For the local comparison omit `--national`. Try `--weekdays-only ends` to bar Saturday and Sunday appointments at the second stop. Use `--snow-mm 150` instead of `--cold-days 3` for a snow-depth test. Both commands accept the map’s inventory, area, scale, approach, priority, stage, individual, county, circle and road settings. `--year` selects the annual weights. It never changes the 2025 weather record.

### How many appointments can both services share?

Open **What if the stops happen on different days?** and choose **Try competing services**. This loads the national January 21–27 trial with seed 1, the three-day cold rule and the same 25% annual growth as the [daily slots example](#who-can-fit-into-the-same-dates). Keep the screened funeral listings, the cremation name screen and the Places cemetery screen. The first appointment can move one day. The second can move two days beyond the planned two-day gap.

The two services draw from the **same 59,339 synthetic arrivals**. Their preferred intact pairs differ. A funeral listing can serve both types on a given day, but each appointment can be used only once. Running the two services separately suggests 3,488 recoveries. Only **2,794** fit together, a difference of **694**.

| Stage | Cremation | Cemetery | Together |
|---|---:|---:|---:|
| Synthetic arrivals | 33,431 | 25,908 | 59,339 |
| Outside intact reach | 13,238 | 9,347 | 22,585 |
| Intact pairs | 20,193 | 16,561 | 36,754 |
| Original bookings still work | 14,984 | 11,605 | 26,589 |
| Displaced | 5,209 | 4,956 | 10,165 |
| No qualifying pair of listings and dates | 2,049 | 1,797 | 3,846 |
| No such pair with spare room | 636 | 709 | 1,345 |
| Lose out when appointments are shared | 1,155 | 1,025 | 2,180 |
| Recover in this allocation | 1,369 | 1,425 | 2,794 |

Start with the displaced row. The last four rows sum to **10,165**. Waiting allows **2,155** more complete journeys than the fixed dates. The other **7,371** displaced arrivals remain without a replacement. Inspect **the two schedules and shared funeral dates**. In the illustrated schedule 135 combinations of funeral listing and date serve both services. On January 21 the first example uses four of its six slots for cremation journeys and two for cemetery journeys. An equally good schedule may allocate those slots differently.

#### Which shares are historical?

The [EPA 2020 NEI technical support document, section 29](https://www.epa.gov/system/files/documents/2023-04/NEI2020_TSD_Section29_Cremation.pdf), Table 29-2 on page 29-3, gives state cremation rates and cites the National Funeral Directors Association’s 2020 report. The 51 entries range from 29.5% in Mississippi to 80.7% in Nevada. The trial applies those historical values to the selected year’s county **resident** estimates. The assigned services, locations, calendars and loads are simulated. These inputs establish neither current county rates nor individual preferences, actual burial shares, operator volumes or booking availability.

**Shift cremation per 1,000** adds the same signed amount to every state share and clips each result to 0–1,000. **Cemetery per 1,000 remaining** applies only to the remainder. Set it to zero to leave that entire remainder unassigned. Such arrivals remain in the population totals and use no modeled appointment. At a shift of +100 and a remainder setting of 800, Wisconsin’s 63.9% becomes 73.9%. The model sends 80% of the remaining 26.1% to a cemetery.

The [service assignment](us_journey_mix.py) gives every county one seeded phase for rounding the cumulative counts. It shuffles service labels within that county before allocating the same annual ordinals to population centers. Changing only the remainder cannot move a cremation arrival into another group. The date draw uses a separate counter. Tracts and block groups therefore keep county dates, shares and totals, including Connecticut’s nine reporting regions. They can yield different journeys. Growth uses each funeral listing’s combined annual load, rounded once, plus one daily extra and any released appointments. Intact work elsewhere in the country stays reserved.

Try changing just one assumption at a time, then select **Test both services**. The area controls follow the existing daily trial. **Entire US** includes competitors outside the selected area. The tables show who recovers in one checked allocation. They do not bound a region’s share among every optimum.

| Scenario | Cremation | Cemetery | Unassigned | Displaced | Fixed | With waiting |
|---|---:|---:|---:|---:|---:|---:|
| National defaults | 33,431 | 25,908 | 0 | 10,165 | 639 | 2,794 |
| Shift +100 and 800 per 1,000 remaining | 39,278 | 16,050 | 4,011 | 9,266 | 583 | 2,524 |
| OSM cemetery inventory | 33,431 | 25,908 | 0 | 11,714 | 756 | 3,051 |
| Wisconsin residents competing locally | 684 | 412 | 0 | 482 | 8 | 34 |

These maxima use the command-line optimizer. The browser can show a range until it has checked a matching allocation. Changing the share assigned to either service can also change how many arrivals lose their original pair. Compare the entire row before interpreting a change in recovery.

#### Why a range?

| Calculation | Fixed dates | With waiting |
|---|---:|---:|
| Give each service all the funeral appointments | 789 | 3,488 |
| Share the appointments but let arrivals switch service | 648 | 2,808 |
| Reserve room by local demand, then match within each service | 612 | 2,720 |
| Maximum while preserving each arrival’s service | 639 | 2,794 |

The first comparison can count the same appointment twice. The second permits a cremation arrival to finish at a cemetery, or the reverse. Both are upper bounds. The [reservation rule](us_journey_joint.py) divides scarce slots according to demand, giving each request less weight when it has more options. The resulting assignments are feasible. If the wider window gives a worse split, the fixed schedule remains available. Without further evidence these tests put the flexible national result between **2,720 and 2,808**.

The optimizer keeps separate routes by service and shares only the first-stop allowance. It produces a list of whole journeys and a set of mathematical weights on demand groups and slots. Each possible journey must use at least one unit of weight in total. Multiply the weights by their available quantities and round the sum down once to bound the whole journeys that can fit. The [offline checker](us_journey_joint.js) checks every assignment, both dates, the service, the available room and the bound using integer arithmetic. **Matching counts prove a maximum**. A gap means the result is still a range. The optimizer gives no preference to shorter distances or waits.

**The maximum counts both services together.** In the OSM cemetery example, two checked schedules fit 3,051 journeys. One fits 1,361 cremation and 1,690 cemetery arrivals. Another fits 1,330 and 1,721. Each arrival keeps its assigned service. What changes is which displaced arrivals get appointments. The service and area columns describe a particular schedule.

The example ships with just the proposed allocations, weights and settings for the first seed. Changing the settings recomputes the trial. Other seeds use the reservation rule and checked upper bounds in the browser. For another scenario, load the corresponding CLI report under **Check a local allocation from the mix command**. It must match the edition, applied rules, inventories, road exclusions, dates, first seed and shares. The reader uses the proposed paths and weights, recomputes its own totals and leaves the local file out of saved links. A mismatched or infeasible allocation stops the test.

#### Reproduce the two-service trial

With the verified `current` and `index` from the [opening check](#verify-before-using), run the following in the atlas environment. The second command creates a fresh owner-local report. Use Wisconsin with **Entire US** and the matching shift and remainder to inspect it in the reader.

```sh
journey=scripts/us_journeys.py
python3 -IB -Werror "$journey" mix "$current" "$index" --arrival 2025-01-21 --cold-days 3 |
  jq '{pool:.distribution.pool, services:.both.services, waiting_gain, separate_overcount,
       fixed:.fixed.recovered, recovered:.both.recovered, upper:.both.upper}'
reports="$base/run-20261220082150/Archive/L-ODBL"
report=$(mktemp -d "$reports/mix.XXXXXXXX") || exit 1
python3 -IB -Werror "$journey" mix "$current" "$index" --arrival 2025-01-21 --cold-days 3 \
  --area WI --national --shift 100 --remainder 800 > "$report/wisconsin.json"
```

Use `--end cemetery --other-end ov_explicit` for the OSM comparison. The inventories must cover different services. Use `--screen-only` to omit the joint optimization. The CLI automatically keeps the checked bounds above 500,000 available legs. Both readers refuse networks with more than five million combined links. Reports larger than 16 MiB cannot be imported. The [national checks](test_us_journey_mix_national.py) include a [separate complete-journey calculation](test_us_journey_mix_control.py), [offline browser replay](test_us_journey_mix_browser.py), changed inputs and a single-service limit on a dated Florida road test. The local receipt is `target/test-logs/us-journey-mix.jsonl`.

### Save and reopen a scenario

**Save view** gives a local link for the applied controls, reference rule, selected GEOID and map measure. Open the link and bookmark it or copy it into a private research note with the edition. The link can contain manual listing removals, a fixed outage, the chosen map radius and the way IDs and inspected center from a completed population road test. Use **Save settings** in the recovery panel to include growth, extra room, the focus area and the choice between original roads and tested exclusions. The other save buttons include those settings too when the panel is open or the inputs differ from their defaults. Its path refers to this drive and requires the matching edition. Keep it private. Reopen the link to return to the saved inputs. Changing an applied view clears its saved marker. Nothing writes a duplicate atlas or stores a scenario on a server.

For a saved road test, reselect `roads.fdc` and press **Test roads**. A study that uses the exclusions for recovery will wait for this check. Click **Test recovery** to compute a new allocation with the restored settings. The link omits file access, results, untested edits inside the road inspector, open dialogs, scroll and zoom positions and annual charts. The reader rejects an incompatible edition, unknown fields, invalid removals and centers outside the requested scope. If a saved view fails, open the verified `CURRENT/index.html` and re-evaluate the assumptions against the current evidence. Never strip the edition check from a link.

The date, slot and two-service panels each have a **Save view** button. The calendar and daily slot links omit the service mix. The two-service link keeps both inventories and the shares you chose. **Save this trial** always uses the settings for the result on screen, even if you save a different panel first. Saving a link leaves a running calculation alone. The main **Save view** includes the dated settings you edit, restore or run. Use **Reset dates & slots** to leave them out. Reopen the link and choose **Replay the calendar**, **Test daily slots** or **Test both services** to calculate results. Reattach any local allocation file for the two-service trial. If the link specifies road exclusions, reconnect the file and rerun the road test first. The reader refuses to substitute original roads for an unverified exclusion.

### Reproduce a service journey

Run the [integrity checks](#verify-before-using) first. Use the little-endian Python environment in [Rebuild from the pinned capture](#rebuild-from-the-pinned-capture) with NumPy. Capacity also requires SciPy. Each [journey command](us_journeys.py) reads the external index pin and checks the two pages and decoded measurements. `verify` additionally streams the whole road file. `trace`, `impact` and `capacity` with excluded ways check the road blocks they read. All output is one JSON object per command. The examples below use `jq` to select fields.

```sh
journey=scripts/us_journeys.py
python3 -IB "$journey" verify "$current" "$index" | jq '{network_sha256,blocks,road_file_bytes,edition:.journeys.edition}'
python3 -IB "$journey" analyze "$current" "$index" --origin 391650319073 | jq '{totals,classes,geography,origin}'
python3 -IB "$journey" analyze "$current" "$index" --remove ov:2ff46d35-ba6d-4f1c-a8c8-4c04cf9c790a | jq '.totals'
python3 -IB "$journey" analyze "$current" "$index" --level TR --entry no-service --cap 250 --origin 09001035400 | jq '.origin'
python3 -IB "$journey" compare "$current" "$index" --entry no-service --origin 480291619021 | jq '{totals,origin}'
python3 -IB "$journey" compare "$current" "$index" --cap 250 --entry no-service --reference '{"local":true}' | jq '.totals'
python3 -IB "$journey" county-loss "$current" "$index" --origin 420034090013 | jq '{totals,origin,allegheny:.service_counties["42003"],harris:.flows["48201"]}'
python3 -IB "$journey" analyze "$current" "$index" --drop-county 42003 --origin 420034090013 | jq '{totals,disruption,origin}'
python3 -IB "$journey" county-loss "$current" "$index" --area TX --level TR --priority total --entry no-service --end cemetery --budget 20 | jq '.totals'
```

The geographic scope is `US`, a state abbreviation or a five-digit county FIPS. Give GEOIDs and FIPS as strings to preserve leading zeroes. Choose `--start ov_funeral` or `ov_extended`. The six `--end` options are `ov_explicit`, `ov_cremation`, `crematorium`, `cemetery`, `usgs_cemetery` and `ov_cemetery`. `--first`, `--second` and `--budget` use miles. `--cap` uses metres. `--local` keeps both listings in the origin state. `--priority total` chooses the shortest total trip. `--year` changes only the year for resident death weights where reported.

In `compare`, `--reference` takes a JSON object of changes from the defaults, with the area, scale and weight year shared. The application displays the exact reference object in **Reference settings for the compare command**. In `county-loss`, `counties` describes unique residents, `service_counties` gives each separate outage, and `flows[service][residence]` records the affected population and an example GEOID. Omitted links have zero assigned exposure. The example favors joint-only losses, then losses despite backups, then other losses and reassignments, with preference for larger centers and then the smaller GEOID.

The `radius-loss` output groups the two local tests by origin county. `additional_examples` picks the most populous affected center with individual backups at each radius, breaking ties by GEOID. For one inspected center, `origin.after.footprints` gives the thresholds, last pairs and counts still available at each radius in `experiment.radii_m`. To apply a **single** fixed circle, supply both `--drop-at` and `--radius-m`. The center must be a listing in the journey tables. It can be outside the current screen. Use an integer from zero through 20,015,115 metres.

```sh
co=081230021051
stop=ov:77ba4dfd-5c48-40df-ab55-3b31221bd067
python3 -IB "$journey" radius-loss "$current" "$index" --origin "$co" | jq '{totals,additional_examples,proof:.origin.after.footprints}'
for m in 249 250
do
  python3 -IB "$journey" analyze "$current" "$index" --origin "$co" --drop-at "$stop" --radius-m "$m" | jq '{circle,inventory,totals,remaining:.origin.after.journeys}'
done
python3 -IB "$journey" compare "$current" "$index" --drop-at "$stop" --radius-m 250 --reference "$(jq -cn --arg id "$stop" '{drop_at:$id,radius_m:249}')" | jq '.totals'
python3 -IB "$journey" radius-loss "$current" "$index" --day 2025-01-23 | jq '.totals'
```

Use the remaining commands to inspect individual roads, weather and competition for room.

```sh
python3 -IB "$journey" trace "$current" "$index" --origin 120570140071 --geometry | jq '.intact | {total_m,shared_um,opposite_direction_um,vertices:[.legs[].vertices]}'
python3 -IB "$journey" trace "$current" "$index" --origin 120570140071 --avoid-way 763602322 --reconsider | jq '{after:.after.total_m,alternatives}'
python3 -IB "$journey" trace "$current" "$index" --origin 120570140071 --avoid-way 10978146 --reconsider | jq '{after:.after.total_m,alternatives}'
python3 -IB "$journey" analyze "$current" "$index" --area 42091 --origin 420912010042 --day 2025-01-25 | jq '{disruption,origin}'
python3 -IB "$journey" calendar "$current" "$index" --cold-days 3 | jq '{peak,totals}'
python3 -IB "$journey" calendar "$current" "$index" --snow-mm 150 | jq '{peak,totals}'
python3 -IB "$journey" analyze "$current" "$index" --day 2025-01-23 --withhold-unknown | jq '.totals'
python3 -IB "$journey" capacity "$current" "$index" --day 2025-01-23 --focus PA | jq '{totals,scenarios,threshold}'
```

For `trace`, specify both `--home` and `--endpoint` to force a particular qualifying pair. Otherwise the rule chooses it. Add `--surviving` for a pair available after listing losses. `--avoid-way` accepts an ID on the original two legs and can be repeated. `--reconsider` keeps the listing suspensions and road exclusions when choosing alternatives. `--geometry` adds ordered positions and directed spans. `_um` fields use micrometres and `_m` fields use metres.

Repeat `--remove` for simultaneous listing losses. Combine `--drop-county`, `--drop-at` with `--radius-m`, and `--day` as needed for shared losses. `--stages homes` or `--stages ends` restricts those common losses to one stage. Cold thresholds are one, three or five days. Snow thresholds are 50, 150 or 300 mm. `calendar` supplies every date and both treatments of missing readings. `capacity` accepts `--growth` with up to ten distinct integer percentages from 0 through 500, `--reserve` in resident equivalents per listing, and `--focus` inside the chosen origin scope.

#### Reproduce a population road test

Use `impact` for an exclusion anywhere on the measured graph. Repeat `--avoid-way` for simultaneous losses. Each ID must be present and unique. Use `capacity` with the same exclusions to test limited room. The two commands keep the original approach pins. Both verify the directory of ways and each block read. They do not need a routing service.

```sh
lewers=ov:8d48a802-d74a-4c2e-a385-9c8ad40c93a2
palmetto=ov:ddcea681-0b1c-443c-819e-bc1488b7fd21
python3 -IB "$journey" impact "$current" "$index" --avoid-way 10978146 --origin 120570140071 | jq '{totals,exclusions,search,origin,dependencies}'
python3 -IB "$journey" impact "$current" "$index" --avoid-way 10978146 --remove "$lewers" --origin 120570141192 | jq '{totals,origin,county:.counties["12057"]}'
python3 -IB "$journey" impact "$current" "$index" --avoid-way 542874375 --avoid-way 702324593 | jq '{totals,movements,centers:(.changed_centers|length)}'
python3 -IB "$journey" impact "$current" "$index" --avoid-way 542874375 --avoid-way 702324593 --day 2025-01-23 | jq '{totals,resident_death_weights}'
python3 -IB "$journey" impact "$current" "$index" --avoid-way 16676785 --origin 371190059261 | jq '{totals,origin,dependencies}'
python3 -IB "$journey" impact "$current" "$index" --avoid-way 16676785 --remove "$palmetto" --origin 371190059261 | jq '{totals,origin}'
python3 -IB "$journey" capacity "$current" "$index" --avoid-way 10978146 --growth 25 36 37 --focus 12057 | jq '{totals,scenarios,threshold}'
python3 -IB "$journey" capacity "$current" "$index" --avoid-way 10978146 --remove "$lewers" | jq '{totals,threshold}'
python3 -IB "$journey" capacity "$current" "$index" --avoid-way 542874375 --avoid-way 702324593 --focus 39165 | jq '{totals,scenarios,threshold}'
python3 -IB "$journey" capacity "$current" "$index" --avoid-way 16676785 --remove "$palmetto" | jq '{totals,scenarios,threshold}'
```

To reproduce the [sensitivity rows](#what-changes-the-estimate), take the first `impact` command and omit `--origin 120570140071`. In turn add `--priority total`, `--level TR`, `--cap 250`, `--entry no-service`, `--first 15 --second 30` or `--budget 20`. Leave the other options at their defaults. A block group GEOID is invalid when the unit is a tract.

`totals` and `counties` count everyone in scope. `changed_centers` contains only the rows changed by adding road exclusions to the intact or listing-only case. `origin` can also describe an unchanged center. It includes all four choices, the best transfer for each surviving first listing, the number of options there, a set of independent journeys and a minimum removal set. `movements` and `dependencies` group by marker role. `search` describes national leg checks before narrowing to the requested origin area. The number of changed rows in a leg table can differ from the number of changed centers. One onward row can serve many centers or none.

#### Repeat the measurement choices

For [the same road loss under all 16 measurement choices](#which-residents-recur-across-assumptions), use this command with the same folder, index and listing ID. It runs all the cases in one process. The output can be large. Keep any saved copies in a private ODbL directory on the research drive.

```sh
python3 -IB -Werror scripts/us_journey_sensitivity.py "$current" "$index" --avoid-way 10978146 --remove "$lewers" |
  jq '{all_settings:.cross_scale.events.joint_only, by_scale:(.levels | map_values({residents, centers, cases: [.cases[] | {case, initial:.totals.intact, road:(.totals.intact - .totals.roads), joint:.totals.joint_only, pair_losses}], joint:.events.joint_only, example:.members["120570141192"]}))}'
```

For the [single-entry check](#does-closing-the-road-act-like-losing-one-listing), change the suspended listing and read the fields for each case.

```sh
sun_city=ov:c6b89701-ddcb-4766-88ae-d3fd3d763030
python3 -IB -Werror scripts/us_journey_sensitivity.py "$current" "$index" --avoid-way 10978146 --remove "$sun_city" |
  jq '.levels | map_values([.cases[] | {case, pair_losses, residents:.totals.either_alone}])'
```

Read `pair_losses` separately from the resident-weighted causes. Suspending listings filters by ID. Excluding roads can only lengthen an eligible leg or make it unreachable. The pairs surviving both shocks therefore form the intersection of the two surviving sets. Subtract the intersection from each count to get the pairs lost exclusively to the other shock. Subtract the union from the intact count to get the pairs lost to either shock alone.

Equal counts can hide different pairs. `same_pairs` requires *both* exclusive losses to be zero. If that holds, applying the listing loss on the altered graph removes no further pair. The test for `same_pairs_and_trips` then checks that no one switches preferred pairs or takes a longer trip on the same pair. Equal rounded costs can still hide a different road geometry.

To repeat the exercise elsewhere, change the way and listing IDs. Repeat either flag for simultaneous removals. Omit `--remove` for a test with roads alone. The additional switches are `--area` for the origin scope, `--local` for state boundaries, `--day` for the three-day cold test and `--withhold-unknown` for missing weather readings. The default funeral and cremation screens and the nearest viable first-stop rule remain fixed.

Within each scale, `events` gives the totals for loss from roads alone (`road_loss_alone`), additional loss after suspending listings (`lost`), loss requiring both (`joint_only`), new dependence on a single listing (`newly_exposed`), switches, same-pair detours and fewer options. The last four also hold listing suspensions fixed. The categories can overlap. `members` gives the case numbers for each affected GEOID. `counties` groups the union and intersection by residence. In `comparisons`, each row changes one factor. Use `only_left`, `only_right` and `both` to distinguish turnover from a net change. Repeat one row with `impact` using its `settings` to inspect individual journeys.

Use `cross_scale.events` to compare resolutions without double counting. In each frequency table, row *i* and column *j* give the count with the event in *i* block-group cases and *j* tract cases. The indices run from zero through eight. The cell at `[8][8]` is the intersection across the 16 cases. The population less the cell at `[0][0]` gives the union. The matched comparisons use a single common rule at both scales.

## Evidence and rebuild

`index.json` records the input hashes, source metadata, category counts and HTML digest. The atlas combines **440,011 observations** and **168,448 pairs of related records**. Counts by role overlap. Source counts below are disjoint.

| Layer | Observations | Meaning and lineage |
|---|---:|---|
| OpenStreetMap | 193,866 | [us_osm.py](us_osm.py) filters the dated US PBF, retaining map tags, outlines and review flags. Geodesic mapped area subtracts holes. It does not measure usable acreage. |
| Overture Places | 39,938 | [us_places.py](us_places.py) preserves dated listings including 352 reported closures and 9,198 with unknown status. |
| USGS | 187,992 | [us_sites.py](us_sites.py) retains cemetery points, identifiers and possible duplicates. |
| New York | 1,767 locations and 1,945 corporations | Registration references, parcel strings and possible point matches have distinct link reasons. |
| CT and CO | 860 | [us_boards.py](us_boards.py) retains business credential histories. Status and date evidence do not establish current authority. |
| EPA | 3,642 | [us_facilities.py](us_facilities.py) extracts ECHO regulatory leads. Air programs and industry codes require review. |
| IRS | 9,832 | [us_markets.py](us_markets.py) retains organization-level reports separately from county employer controls. No amount is assigned to a site. |
| VA | 169 | [us_va_cemeteries.py](us_va_cemeteries.py) preserves historical inventory and grouped locator evidence. Space labels are historical. |

[us_counties.py](us_counties.py) assigns clear interiors with full TIGER boundaries. Browser outlines are simplified. [us_network.py](us_network.py) retains competing symmetric evidence links from point containment, shared identifiers, registration, membership, names and addresses. It also stores proximity links for inspection. [us_access.py](us_access.py) adds the access layer to that same build. Its [browser fragment](us_access.html) loads only the selected resolution and inventories on demand. Source 4.19 remains **provisional (P)**. The reader uses the pinned Census tables only. It does not geocode resident addresses.

### Places provenance

The [Overture Maps Foundation Places](https://docs.overturemaps.org/guides/places/) capture uses release **2026-12-16.0**. The 16 GeoParquet files total 13,038,027,426 bytes. The reader checks content ranges, part hashes, ordered composite SHA-256 and row counts. Of 99,022,406 rows, 155,480 match a deathcare term in the basic category or primary, alternate or hierarchical taxonomy. Names alone cannot qualify a row. The US address and coordinate prefilter keeps 39,939 rows. Normalizing territorial codes removes one further row. The atlas retains 39,886 county interiors, 23 boundary cases and 29 state conflicts. Only unambiguous interiors can supply a missing state. A disagreement stays unresolved.

The independent projection stores the Overture feature ID, version, source file, point, categories, name, brand, state, locality, postal code, status, score and provider history where available. It omits street addresses, contact details and provider-specific record IDs. The [provider attribution](https://docs.overturemaps.org/attribution/) for this projection includes Overture, Overture-signals, Meta, Microsoft, BrightQuery, Uberall and Birdeye under CDLA-Permissive-2.0 and Foursquare under Apache-2.0. The manifest retains the reported terms for each dataset. Unrecognized combinations fail capture. Source 4.16 remains provisional. Keep all joined output in the owner-only ODbL directory.

### Verify the road evidence

The **Road access** diagram and distances in `index.html` do not need the raw road files at query time. The road audit uses the projected network and distance tables beside the original map under `L-ODBL`. Start with the verified `current` and `index` above. Check the atlas pin before reading any child pin. Keep graph and atlas replays in fresh external directories.

```sh
run="$base/run-20261220082150"
lane="$run/L-ODBL"
graph="$lane/roads-261219"
projection="$lane/road-trips-261219"
graph_pin=$(jq -er '.provenance.roads.graph_sha256' "$current/index.json")
projection_pin=$(jq -er '.provenance.roads.index_sha256' "$current/index.json")
printf '%s  %s\n' "$graph_pin" "$graph/index.json" "$projection_pin" "$projection/index.json" | shasum -a 256 -c -
python3 -IB -Werror scripts/us_road_graph.py check "$graph" "$graph_pin"
python3 -IB -Werror scripts/test_us_road_graph.py "$graph" "$graph_pin"
python3 -IB -Werror scripts/test_us_road_graph.py --border "$graph" "$graph_pin" "$current" "$index"
python3 -IB -Werror scripts/test_us_roads.py --verify "$current" "$index" --chrome
```

The graph replay reads every shard and checks its SHA-256, byte layout, ordering, coordinates, allowed directions and aggregate counts. The graph manifest SHA-256 is `b6051a9df95c45c3e25f02ad185f31f280cfb1fe814cbc9e8f60d3721867d88d` in [us_road_graph.CAPTURE](us_road_graph.py). The projection binds the exact catalog, population centers, map provenance, inventory order and direct distances. The atlas builder checks every destination, component, road backup and stricter-cap change before embedding it. A listing retained under a stricter cap must keep its place relative to other retained listings.

The offline `--border` audit checks the **national** graph at all 562 DC block groups. It includes nearby roads and listings beyond the District boundary. For any trip within 10 miles, the whole path must lie within that distance of its origin, up to rounding. The audit widens the search to over 22 km, covers approaches and includes long road segments crossing the area. It splits the original polylines at attachments and uses a separate forward SciPy search without contracting shape nodes. It compares both destination IDs and distances within 10 miles for all nine inventories, two approach limits and both entry rules. That gives 20,232 comparisons, including centers with no qualifying route.

The same audit checks **23,204,520** possible first and second choices nationwide across both geographic resolutions, both entry rules, both limits and nine inventories. It preserves missing choices and compares each known distance with the direct distance to the **returned** marker. It also checks that widening a nested inventory cannot increase either ranked distance and that each example shape agrees with its approaches, road class lengths and total. An independent shortest-path calculation covers the DC comparison. The national checks are consistency tests. Neither can establish that the roads or listings reflect conditions on the ground.

Read `target/test-logs/us-road-graph.jsonl` for the shard replay, `target/test-logs/us-road-border.jsonl` for the route audit and `target/test-logs/us-roads-verify.jsonl` for the installed atlas checks. The last command above runs the CLI and offline Chrome against the installed page. It checks single losses and their causes, comparisons in both directions and the eight-test maps. It also presents tract routes in place of block group routes in memory. An invalid primary selection must hide its results. An invalid comparison must leave the primary view usable. Both must recover when the correct tables are read again.

To repeat the expensive derivation, use the same environment as the rebuild below with Numba 0.68.1 and llvmlite 0.50.0. The raw capture reads the dated US PBF into RAM. The distance engine loads the projected road arrays, contracts the graph and runs nine searches with two approach limits each. Keep the run on a large-memory machine. The final page does not retain the full graph.

```sh
road_stamp=$(date -u +%Y%m%dT%H%M%SZ)
python3 -IB -Werror scripts/us_road_graph.py capture "$lane/graph-$road_stamp"
cmp "$lane/graph-$road_stamp/index.json" "$graph/index.json"
python3 -IB -Werror scripts/us_road_routes.py "$lane/graph-$road_stamp" "$graph_pin" "$current" "$index" "$lane/measure-$road_stamp"
cmp "$lane/measure-$road_stamp/index.json" "$projection/index.json"
```

The distance engine needs only the base layers of its atlas input. For a reconstruction without the installed page, first build a temporary input with `us_paths.py build` and the same map and Places parameters as below. Pass that fresh folder and its verified index digest to `us_road_routes.py`. Preserve the original captures. The output of this intermediate step is never a replacement for `CURRENT`.

[The graph tests](test_us_road_graph.py) also accept `--spatial` for geometry and direction tests and `--district "$current" "$index"` for an independent online audit using the same date's **District of Columbia** extract. That smaller scope has 562 populated block groups and 32 screened DC funeral listings. The test compares the batched projection with a whole-file reader, checks spherical bearings against all connector segments for every location and solves the original uncontracted graph forward from every origin at both caps. It compares both ranked IDs and costs, independently checks connectivity with directions ignored and follows every available primary path back to its destination. The district extract truncates some routes. It cannot substitute for national results.

### Verify the journey evidence

The [opening check](#verify-before-using) verifies the index first, then reads the three file digests from that verified index. Look for four successful checks. These four files contain the data and both research chapters for edition `4e039ce52a6763167629`.

| File | Bytes | SHA-256 |
|---|---:|---|
| `index.json` | 48,349 | `6b156ae95dafaa86ba609a850bfb2c9be6743b5a713d7a93bc56eb5aa56aa2d8` |
| `index.html` | 245,411,425 | `389b1daddf035ae6daba013b2eb766e372ac50fa34ab9beca486fbe46c6679db` |
| `journeys.html` | 217,559,243 | `504834ea2ec6772f86fbd3bee066c34f56591256cbd67d521ae112503ac84417` |
| `roads.fdc` | 2,789,154,611 | `e6f1ac6d80d2dce3679e9f491ce340f3cdc31b3ea1fc9ac6caeaf5db33e99821` |

To reproduce the previous calendar studies in their original edition, use `run-20261220082150/Archive/L-ODBL/installed-958329b86e9e6a7ba690-before-354846a1b124fc73dbda/`. Verify its own `index.json` against `3645926a04acfdb0df72957caee1bb1f16f055f4f2fc4253cb76d11f3074e83b` and follow the checks in that folder’s guide. Each edition has its own study links.

For a saved two-service link from `354846a1b124fc73dbda`, use `run-20261220082150/Archive/L-ODBL/installed-354846a1b124fc73dbda-before-4e039ce52a6763167629/`. Check its `index.json` against `d0adbb987addd97bc36299e702c2223cf39c5261da22ce39d1cae393d4d0354b`. Replace only the directory before `journeys.html` in the link. Keep the part starting with `#` intact. On narrow screens, open the archived `guide.html` directly.

Start with the four verified files under `CURRENT` and the variables in [Verify the road evidence](#verify-the-road-evidence). The journey tables, street graph and example geometry are reproducible inputs to the same two-page edition. The map, layer order, eligibility masks, dimensions and checksums are part of its identity. Treat every join by observation ID as specific to this capture.

```sh
legs="$lane/journey-legs-261219"
shapes="$lane/journey-shapes-261219"
network="$lane/journey-network-261219"
legs_pin=$(jq -er '.provenance.journeys.legs_sha256' "$current/index.json")
shapes_pin=$(jq -er '.provenance.journeys.shapes_sha256' "$current/index.json")
network_pin=$(jq -er '.provenance.journeys.detail_sha256' "$current/index.json")
printf '%s  %s\n' "$legs_pin" "$legs/index.json" "$shapes_pin" "$shapes/index.json" "$network_pin" "$network/index.json" | shasum -a 256 -c -
cmp "$network/roads.fdc" "$current/roads.fdc"
python3 -IB -Werror scripts/test_us_journey_routes.py --spatial
python3 -IB -Werror scripts/test_us_journey_routes.py --dc "$graph" "$graph_pin" "$current" "$index" "$legs" "$legs_pin"
python3 -IB -Werror scripts/test_us_journey_routes.py --closures "$graph" "$graph_pin" "$current" "$index"
python3 -IB -Werror scripts/test_us_journey_trace.py --graph "$network" "$network_pin" "$current" "$index"
python3 -IB -Werror scripts/test_us_journey_capacity.py --flow
python3 -IB -Werror scripts/test_us_journey_timing.py
python3 -IB -Werror scripts/test_us_journey_slots.py --flow
python3 -IB -Werror scripts/test_us_journey_timing_national.py --verify "$current" "$index" --chrome
python3 -IB -Werror scripts/test_us_journey_joint.py --solve
python3 -IB -Werror scripts/test_us_journey_mix.py --flow
python3 -IB -Werror scripts/test_us_journey_mix_national.py --verify "$current" "$index" --chrome
python3 -IB -Werror scripts/test_us_journey_counties.py --national "$current" "$index"
python3 -IB -Werror scripts/test_us_journey_footprint.py --national "$current" "$index"
python3 -IB -Werror scripts/test_us_journey_ways.py --national "$current" "$index"
python3 -IB -Werror scripts/test_us_journey_impact.py --national "$graph" "$graph_pin" "$current" "$index"
python3 -IB -Werror scripts/test_us_journey_borders.py --national "$graph" "$graph_pin" "$current" "$index"
python3 -IB -Werror scripts/test_us_journey_sensitivity.py --national "$current" "$index" "$run/cenpop2020"
python3 -IB -Werror scripts/test_us_journeys.py --verify "$current" "$index" --chrome
```

#### From source records to an estimate

A row of the trip table is a measurement. Eligibility, assignment and hypothetical room are separate calculations. To investigate a surprising result, start from the experiment and work back to a pair and its two measurements.

| Question | Implementation | Evidence to inspect |
|---|---|---|
| Which records entered the test? | [Inventory and assembly](us_journeys.py) and [scenario rules](us_journey_model.py) | Source IDs, inventory masks, coordinates and removal causes. A duplicate ID and two IDs at the same site are different problems. |
| Was a qualifying pair omitted? | [Directed measurements](us_journey_routes.py) and [pair calculation](us_journey_model.py) | The first and second tables contain every in-range leg under the outer limits. Try the center with a larger limit or a different approach. Check both legs of each surviving pair. |
| Why do two rules give different results? | [Same-center comparison](us_journey_compare.py), [county losses](us_journey_counties.py) and [circular losses](us_journey_footprint.py) | Compare which pairs survive for the same residents. A gain elsewhere can conceal a local loss. |
| Did a road change remove every alternative? | [Street file](us_journey_graph.py), [route inspector](us_journey_trace.py), [way lookup](us_journey_ways.py) and [population analysis](us_journey_impact.py) | Inspect the two directed legs, way IDs and replacement, then check the changed centers and the origin-county ledger. |
| Is the result sensitive to how the trip is measured? | [Repeated experiments](us_journey_sensitivity.py) and [independent sets](test_us_journey_sensitivity.py) | Match the same residents across entry rules and Census scales. Test whether two shocks remove the same pairs. |
| Why can a surviving pair fail to absorb all demand? | [Two-stage allocation](us_journey_capacity.py) | Verify the original assignments, geographic exclusions, achievable flow, cut and focus interval. |
| Does the browser answer the same question? | [Service journeys](us_journeys.html), [road analysis](us_journey_impact.js), [recovery](us_journey_capacity.js) and [browser tests](test_us_journey_browser.py) | The browser recomputes from embedded measurements plus selected road blocks. The offline tests compare the results to separate command runs and refuse mismatched files. |

This research atlas stays on the owner’s drive in the ODbL area. Its listing IDs, simulated suspensions and hypothetical assignments carry no authority in the Rust simulation. The authenticated core atlas has separate inputs and admission checks.

**Build the candidate trips.** [The measurement engine](us_journey_routes.py) runs bounded shortest-path searches from each of 32,788 candidate first listings. It reverses road arcs for the incoming search and keeps the original direction for onward travel. Each target contributes its own approach. The search stops when the next distance cannot round into the limit even with a zero exit cost. It keeps every target that fits. There is no fixed number of alternatives per origin.

| Measurement | Input rows | Possible target IDs | Stored directed legs | Largest limit |
|---|---:|---:|---:|---:|
| Center to first listing | 375,503 | 32,788 | 23,322,516 | 15 miles |
| First listing to second listing | 32,788 | 376,243 | 17,110,873 | 30 miles |

The 375,503 rows include the two original scales plus 53,218 alternative entries at centers initially attached to service roads. Multiple inventory screens share the same sorted IDs and measured costs. The sum of **40,433,389** stored legs is distinct from the number of complete three-point combinations. One onward trip can serve many different origins. Each binary table has little-endian 32-bit row offsets including a sentinel, 32-bit target ranks and 16-bit metre costs. The embedded copy separates the byte planes and stores distance differences before compression. The reader restores and checks the exact original bytes.

**Check the geography.** The builder checks components, approaches, nondecreasing costs, duplicate IDs and a spherical lower bound for each directed leg. It compares the first two eligible choices with the separate nearest-two solver for both first screens, both approach limits, both entry choices and both scales. The measurement also compares the first two transfers with independent reverse searches for all six second-service screens and both approach limits. These share the road interpretation and coordinates.

The [DC audit](test_us_journey_routes.py) uses an independent forward SciPy solver on the original uncontracted polylines, including surrounding states. The window extends beyond the largest possible combined journey. Its graph contains 4,598,001 vertices and 8,888,386 directed arcs. Both entry rules at 562 block groups and 206 tracts yield 1,536 origin checks. The test compares every in-range ID in order, including the absence of any choices. It checks 196,953 first legs and 152,964 onward legs at all 160 reachable first listings. This is an independent search check for the DC region. It shares the source and the attachment convention. It cannot confirm actual eligibility or national completeness of the map.

**Check road closures.** The [way exclusion audit](test_us_journey_routes.py) cuts the original directed edges around the Ohio and Florida examples. For each area it tests intact roads, each of two ways alone and both together. Forward searches over the uncontracted geometry check the two fixed legs, every first listing’s best surviving onward trip, the full ordering of alternatives and the selected replacement under both priorities. The eight network configurations share the original approach choices. These checks concern two areas under the default screens.

**Inspect the road file.** [The graph packer](us_journey_graph.py) writes 784,534 entry and listing attachment records and 4,510 compressed blocks of up to 8,192 vertices. Each directed arc retains its mapped way, physical span, orientation, cost, class and intermediate shape points. `roads.fdc` is 2,789,154,611 bytes. [The geometry audit](test_us_journey_trace.py) recomputes all 88,130,318 directed arc lengths, reading 329,401,191 intermediate positions counted in directed order. The largest absolute discrepancy from the stored cost is below 0.014 m. It also checks every attachment and solves all 196 illustrated legs again from the local file. The coordinates have finite precision. Agreement between representations is no estimate of real-world spatial accuracy.

**Check every way lookup.** The [way directory](us_journey_ways.py) adds 16,977,596 bytes before compression inside `journeys.html`. Its SHA-256 is `52d0cbc85b4e69afe36b05d9deb51cd186ef1a7edb15cb7614b94c1dde882a7d`. One table points from ranges of 1,024 way IDs to blocks that may contain them. A second points from blocks of starting vertices to blocks of ending vertices. Both readers compare the full ID, including every disconnected piece. The [directory audit](test_us_journey_ways.py) checks both tables against all 88,130,318 directed arcs, including cross-block links. The smaller checks cover collisions within a range, one-way edges, rounding and rank changes within one metre.

**Which distances need a new search?** Any previously shortest path affected by an exclusion has a prefix up to and including its first removed arc, and a suffix after its last removed arc. Both outside portions can be bounded on the surviving graph. Search backward from the starts of the removed arcs with their lengths already charged. Search forward from the ends with zero initial cost. The two minima, plus the two unchanged approaches, are a lower bound even if the minima came from different arcs. A previously stored distance of `m` metres can represent at most `m × 1,000,000 + 499,999` micrometres. When the bound exceeds that number, the path could not have used a removed arc. An excluded road can never bring a formerly ineligible leg into range.

[The population calculation](us_journey_impact.py) reruns every unresolved leg with all selected arcs absent. It groups searches by the smaller set of distinct starts or ends. It resolves any new metre ties against exact costs and IDs before ranking. For each first listing, the usable second trips form a prefix of the sorted choices up to the remaining combined budget. Counting those prefixes yields all viable pairs without keeping a separate copy for every center. The [browser](us_journey_impact.js) computes its own results from the same measurements.

**Compare with unsimplified roads.** The [Florida and Ohio audit](test_us_journey_impact.py) and [Carolina audit](test_us_journey_borders.py) remove the requested IDs on the original directed graph. Each checks that the entire way fits inside a measured window. The surrounding margin includes the full length of any candidate detour plus the approach search. Reverse searches check trips into first listings and forward searches check all transfers. The counts below include every eligible default leg in the audited rows, even where no complete journey results.

| Original graph | Vertices | Arcs intact | Arcs after | First legs intact → after | First rows changed / checked | Transfer legs intact → after | Transfer rows changed / checked |
|---|---:|---:|---:|---:|---:|---:|---:|
| Florida | 2,478,021 | 4,811,865 | 4,811,843 | 206 → 160 | 46 / 85 | 503 → 500 | 1 / 69 |
| Ohio | 3,050,898 | 6,143,802 | 6,143,666 | 21,795 → 21,610 | 167 / 821 | 107 → 106 | 12 / 169 |
| Carolinas | 3,790,421 | 7,534,655 | 7,534,621 | 2,189 → 2,188 | 4 / 264 | 143 → 143 | 0 / 72 |

The audits substitute these independent rows and enumerate the original 31,195,407 pairs and the surviving choices across 3,144 counties. The four [limited-room examples](#can-displaced-residents-still-find-room) are also checked by an independent linear program with one variable for each complete alternative at a displaced center. It verifies an integer feasible allocation at the optimum, including the growth boundary and the preceding percentage. These checks cover three regions and specific combinations of losses. They share the map, eligibility screens and attachment assumptions. They cannot validate travel conditions or availability.

**Check repeated exposure.** For each scale the [sensitivity test](test_us_journey_sensitivity.py) launches eight separate `impact` commands. It compares the entire changed-center output by digest and checks every total, then reconstructs the affected sets from the four route results at each center. It reconciles all case memberships, frequency bins, affected counties and one-factor comparisons. The portable tests include all 256 possible subsets of the eight rules. A separate calculation reads `CenPop2020_Mean_BG.txt` and `CenPop2020_Mean_TR.txt` from the pinned Census capture. It checks the population for every GEOID against the values in the atlas, then expands the tract sets into their constituent block groups. Every cell of the frequency tables and all eight matched comparisons for each event must agree. See `us-journey-sensitivity.jsonl`.

**Check the cut at Sun City Center.** The same test walks the incoming arcs left at the fixed attachment and checks every possible exit block. It verifies all four vertices, the two boundary crossings, the way on each crossing and the absence of any other attachment. It finds the first stop in both intact distance tables, independently counts qualifying combinations in each of the 16 cases and checks every affected GEOID. The second 16-case run compares the Sun City Center suspension with the road exclusion. The portable test covers all 256 ways to select two surviving sets from four pairs, including equal counts with different members.

**Check alternatives and common losses.** [The county audit](test_us_journey_counties.py) enumerates all 31,195,407 default pairs across all populated block groups, taking the intersection of the two listing counties across the possible journeys at each center. It checks all 3,144 origin totals, all 3,144 service-county results and 2,612 nonzero residence-to-service links. Separate replays remove Allegheny and Harris counties individually and check the seven assignment and loss measures in every origin county. The smaller exhaustive checks include every graph on three first and three second stops, the two-by-two cases under every pair of suspension sets and 8,192 combinations of county assignments, connections, priorities and budgets on a two-by-three network. [The weather checks](test_us_journeys.py) compare annual sets with individual days and both treatments of unknowns. [The capacity checks](test_us_journey_capacity.py) compare maximum flows and cuts with direct enumeration.

[The radius audit](test_us_journey_footprint.py) independently enumerates every eligible pair from raw table rows under the defaults. It computes separations with the great-circle cross product and dot product, then compares all seven radii, both anchor roles, their union and intersection, additional exposure, the 3,144 county tables and the example selections. The small tests compare explicit removals at the failure radius and one metre short, across all 64 two-by-three networks under both priorities and three budgets. The [offline browser tests](test_us_journey_browser.py) use the installed Chrome engine with networking disabled. They check county and radius tables against CLI output, inspect way loss and reassignment, restore saved inputs and reject stale or malformed links.

The logged tests write `us-journey-routes.jsonl`, `us-journey-dc.jsonl`, `us-journey-closures.jsonl`, `us-journey-geometry.jsonl`, `us-journey-capacity.jsonl`, `us-journey-counties.jsonl`, `us-journey-footprint.jsonl`, `us-journey-ways.jsonl`, `us-journey-impact.jsonl`, `us-journey-borders.jsonl`, `us-journey-slots.jsonl`, `us-journey-timing.jsonl` and `us-journeys-verify.jsonl` under `target/test-logs/`. Check each final summary, the failed steps, and the index digest for the installed-page run. The CLI and offline browser use separate implementations of selection, comparison, reassignment, county and circular loss, population road loss, allocation and on-demand road search over the same evidence. The browser checks include full changed-center, movement and listing-dependence comparisons, case-by-case route proofs and the first sufficient growth under the same road exclusions.

#### Check the appointment dates and daily room

The [calendar tests](test_us_journey_timing.py) enumerate individual pairs and actual service dates in small networks with alternative routes. They cover binding joint costs, circle expiry, weekday exclusions, incomplete measurements, cross-county weights and year-end cutoffs. The [daily slot tests](test_us_journey_slots.py) exhaustively assign individual arrivals or leave them out. They check both regional extrema and each service date. The annual growth check visits every percentage from 0 through 500 and verifies that no existing day loses a slot.

The [national check](test_us_journey_timing_national.py) reads both ordered trip matrices and the station series separately. For the three-day cold experiment it takes unions over qualifying neighbors for each service gap, then checks 14 population counts and four earliest-finish counts per date. It also compares all 365 dates in the zero-wait, zero-gap experiment with the existing calendar. A separate allocation calculation uses cumulative county quotas, explicit slot placement and one variable per admissible arrival and pair of dated listings with room. It separates independent sets of constraints and checks the dual bound against **every** eligible column. It also fixes the optimum and solves directly for the minimum and maximum Pennsylvania allocation.

The [offline browser checks](test_us_journey_timing_browser.py) compare all dates and reporting counties with the CLI, including evidence at the chosen centers. They check the four optima and cuts, then reconcile each solver’s own timetable. They also exercise temporary site and road windows, the alternate road entry, tracts, local restrictions, incomplete measurements, canceled work, invalid bookmarks, restored inputs and narrow screens. The JavaScript solver and SciPy can return different feasible timetables with the same maximum. A matching upper bound, valid dated choices and conservation at both stops are required in each.

#### Check the historical mix and competing journeys

The [source reader](us_disposition.py) checks the exact section 29 PDF, the 51 state labels and their per-thousand values. It checks the approved calibration scope against `registries/sources.toml`, `planning/research/R6_public_data_catalog.csv` and `registries/excluded_sources.toml`. The verified PDF digest is `37ae7c75849450f4b99b8544a9692450b2ac544072d726d2feef17651cd6d37a`. The sorted table digest is `f4ee727683db5ef1dd3e418ac4b97e602555f1244c76eb58fd0cb6c6bd26c317`.

Run these checks in an environment with pypdf 6.4.2 and Poppler’s pdftotext 26.04.0. The two extractors independently read the rows and the two printed columns. The atlas builder uses the checked capture offline. Only the optional recapture needs a connection and a new directory.

```sh
run="$base/run-20261220082150"
python3 -IB -Werror scripts/test_us_disposition.py --verify "$run/epa-mix-2020-nei"
python3 -IB -Werror scripts/us_disposition.py verify "$run/epa-mix-2020-nei"
```

```sh
fresh="$run/epa-mix-$(date -u +%Y%m%dT%H%M%SZ)"
python3 -IB -Werror scripts/us_disposition.py capture "$fresh"
cmp "$run/epa-mix-2020-nei/section29.pdf" "$fresh/section29.pdf"
cmp "$run/epa-mix-2020-nei/per_thousand.json" "$fresh/per_thousand.json"
```

The [joint tests](test_us_journey_joint.py) exhaust small assignments and include a case where a fractional solution exceeds the integer maximum. The [mixed-service tests](test_us_journey_mix.py) check label rounding, regional competition, disjoint endpoints and fixed schedules that remain feasible after widening a window. The [independent national comparison](test_us_journey_mix_control.py) reconstructs each center’s annual and daily draws from cumulative population totals. In the partial-share example it compares all 3,144 county equivalents at both scales, including the unassigned remainder. For the winter example it builds complete journeys from directed distances and the three-day station windows, then checks the proposed assignments and upper bounds against every feasible path. For a program with at least 100,000 legs and fewer than half fractional after the continuous solve, the optimizer first holds the whole legs fixed and solves the remaining balances. It accepts that schedule only if it reaches the full checked upper bound. Otherwise it reopens every leg. Rebuilds recompute the default allocation from the input tables. Changes to the historical source or assignment digest stop the build.

### The offline field guide

Inside `L-ODBL/CURRENT`, open `guide.html` for a searchable rendering of [this document](#open-the-current-edition). It works offline. Select a study in the menu to jump to the explanation. **Open study** opens Service journeys in a new tab with the corresponding inputs. The guide carries the same edition ID in all its atlas links. Look for **CURRENT** at the top. A guide in an archive or copied elsewhere says **Research replay**. A tab left open across an update may still show the earlier page. Reopen from the fixed folder and compare the edition with the index.

The 18 studies restore their own original settings, including the relevant comparison rule, approach or listing suspension. Five also carry road exclusions. For those, grant access to the matching `roads.fdc` and select **Test roads**. The link includes no permission to read files. The Florida road loss and cold spell recovery studies also set the allowances and focus area. Run **Test recovery** to calculate the results. Five studies open the dated experiment. Use **Replay the calendar** for the Wisconsin and Florida examples and **Test daily slots** for the two single-service intake examples. Select **Test both services** for the shared appointment example. Search the guide by GEOID, place, rule or command. On a small screen choose **Find**. Select a result to jump to its paragraph. Press Escape to clear the search. External source citations need a connection. References to `scripts/` identify the implementation in this repository.

[The guide builder](us_atlas_guide.py) first verifies both chapters, the measured data and all road blocks. It checks that the source names this edition and gives the exact sizes and digests of the four atlas files. It renders the Markdown with Pandoc 3.9.0.2 into one self-contained page. Edit only `scripts/US_ATLAS.md` for changes to the text. In the same environment as the atlas, verify the page by regenerating it in memory and comparing every byte. The guide and ten PNG previews are companions to the four atlas files.

```sh
python3 -IB -Werror scripts/us_atlas_guide.py verify "$current" "$index"
python3 -IB -Werror scripts/test_us_atlas_guide.py --verify "$current" "$index" --chrome
```

The [guide tests](test_us_atlas_guide.py) check the source and index bindings, navigation, search, narrow layouts, actual chapter links and every saved example with networking disabled. Check `target/test-logs/us-atlas-guide.jsonl` for the terminal result. For a fresh, verified replay, use `us_atlas_guide.py build` once on the new external directory. An existing guide is never overwritten. A new edition needs its own verified index, updated field guide, rendered reader and previews. Rehearse all ten views on the replay first. After promotion, capture them once in the fixed folder so the screenshots show the current location.

The [preview command](us_atlas_previews.py) verifies the edition and reader, then drives Chrome offline through the regular controls. It checks the example results and the dimensions of the images. It refuses to overwrite any of them. The receipt includes sizes and SHA-256 digests. Browser versions, fonts and the location label can affect the pixels. On a fresh replay, use either the command below or the guide test with `--chrome --previews`. Rerun the guide test without `--previews` to leave existing images in place.

```sh
python3 -IB -Werror scripts/us_atlas_guide.py previews "$replay" "$index"
```

### Recompute the journey inputs

Use the same large-memory environment and external scratch as the road audit. The built-in names `journey-legs-261219`, `journey-shapes-261219` and `journey-network-261219` refer to the source map date. A full rebuild can first construct a temporary `us_roads.py build` input from the base sources and the verified road projection. Pass that folder and its index digest in place of `current` and `index` below. Intermediate inputs stay in the external ODbL area.

```sh
stamp=$(date -u +%Y%m%dT%H%M%SZ)
fresh_legs="$lane/measured-legs-$stamp"
fresh_shapes="$lane/measured-shapes-$stamp"
fresh_network="$lane/measured-network-$stamp"
python3 -IB -Werror scripts/us_journey_routes.py "$graph" "$graph_pin" "$current" "$index" "$fresh_legs" --workers 2
for file in index.json first.bin second.bin
do
  cmp "$legs/$file" "$fresh_legs/$file" || exit 1
done
python3 -IB -Werror scripts/us_journey_routes.py "$graph" "$graph_pin" "$current" "$index" "$fresh_shapes" --illustrate "$fresh_legs" "$legs_pin"
cmp "$shapes/index.json" "$fresh_shapes/index.json"
python3 -IB -Werror scripts/us_journey_graph.py "$graph" "$graph_pin" "$current" "$index" "$fresh_network"
cmp "$network/index.json" "$fresh_network/index.json"
cmp "$network/roads.fdc" "$fresh_network/roads.fdc"
```

The leg tables reproduced byte for byte with two and three workers. Independent rebuilds of the example shapes, block directory and entire compressed road file also matched. These comparisons test repeatability from the pinned captures. The default bounds limit supported questions to places within 15 miles of the first stop and 30 miles from there to the next. Longer distances require new measurements.

### Rebuild from the pinned capture

Use the existing external inputs. The guide uses Pandoc 3.9.0.2. The reference build used Python 3.13.9, NumPy 2.5.5, SciPy 1.18.1, Shapely 2.2.0 and Playwright 1.56.0 with installed Chrome. Places capture and replay use PyArrow 26.0.1. For raw map extraction only, the environment also included osmium 4.4.0 and pyproj 3.8.0. Use an external scratch directory for browser profiles. Every output below requires a fresh destination.

```sh
run="$base/run-20261220082150"
map="$run/L-ODBL/us-261219"
map_pin=77186dca6954ae195e397dc6b762ed6594d89d5e206f20b0e4ddc3897e97775c
places="$run/places-261216"
places_pin=632b58863acc7047628d7db517b400db71a73b12d5a846d302bf367041dc325f
stamp=$(date -u +%Y%m%dT%H%M%SZ)
build="$run/L-ODBL/build-$stamp"
replay="$run/L-ODBL/replay-$stamp"
python3 -IB -Werror scripts/us_journeys.py build "$run" "$map" "$map_pin" "$places" "$places_pin" "$build"
python3 -IB -Werror scripts/test_us_journeys.py "$run" "$map" "$map_pin" "$places" "$places_pin" "$replay" --chrome
for file in index.json index.html journeys.html roads.fdc
do
  cmp "$build/$file" "$replay/$file" || exit 1
done
printf '%s  %s\n' "$index" "$build/index.json" | shasum -a 256 -c - || exit 1
python3 -IB -Werror scripts/us_atlas_guide.py build "$build" "$index"
python3 -IB -Werror scripts/us_atlas_guide.py build "$replay" "$index"
cmp "$build/guide.html" "$replay/guide.html" || exit 1
python3 -IB -Werror scripts/test_us_atlas_guide.py --verify "$replay" "$index" --chrome --previews
python3 -IB -Werror scripts/test_us_journey_slots.py --flow
python3 -IB -Werror scripts/test_us_journey_timing_national.py --verify "$build" "$index" --chrome
python3 -IB -Werror scripts/test_us_journey_joint.py --solve
python3 -IB -Werror scripts/test_us_journey_mix.py --flow
python3 -IB -Werror scripts/test_us_journey_mix_national.py --verify "$build" "$index" --chrome
python3 -IB -Werror -m unittest discover -s scripts -p 'test_us_*.py'
```

The run contains `counties/`, `bulk/tl_2023_us_county.zip`, `rosters/`, `va-archive/`, `cenpop2020/`, `pep2025/`, `ghcn-2025/`, `qcew-2019-2025/` and `epa-mix-2020-nei/`. The input pins are in `us_network.PINS`, `us_counties.PINS`, `us_counties.TIGER`, `us_access.FILES`, [us_demography.FILES](us_demography.py), [us_weather.FILES](us_weather.py) and [us_workforce.CAPTURE](us_workforce.py). The map pin authenticates the isolated extracted shards. The source PBF digest is in `us_osm.PBF_SHA256`. Only a fresh capture needs network access. For independent verification, use separate destinations.

```sh
python3 -IB scripts/us_access.py capture "$run/census-$stamp"
python3 -IB scripts/us_demography.py capture "$run/pep-$stamp"
python3 -IB scripts/us_places.py capture "$run/places-$stamp"
python3 -IB scripts/us_weather.py capture "$run/ghcn-check-$stamp"
python3 -IB scripts/us_workforce.py capture "$run/qcew-check-$stamp"
cmp "$run/qcew-2019-2025/index.json" "$run/qcew-check-$stamp/index.json"
```

The Places recapture transfers about 13 GB and processes one file at a time in memory. Only the projected records and manifest persist. Compare the resulting index digest against `places_pin`. NOAA revises its files over time. The weather capture refuses a change in any of the five files, including the release marker and format notes. BLS can revise earlier quarters. Preserve the original `ghcn-2025/` and `qcew-2019-2025/` for exact replay. The workforce capture rejects a changed manifest. Investigate any file or registry drift before adopting a new vintage.

Use [us_journeys.py build](us_journeys.py) for the complete atlas. It reads `road-trips-261219/`, `journey-legs-261219/`, `journey-shapes-261219/` and `journey-network-261219/` beside the map. The builder verifies all four pins before attaching those inputs. To test fresh reproductions in that same directory tree, pass `--road "$lane/measure-$road_stamp" "$projection_pin"`, `--legs "$fresh_legs" "$legs_pin"`, `--shapes "$fresh_shapes" "$shapes_pin"` and `--network "$fresh_network" "$network_pin"` to the build command. See the [road](#verify-the-road-evidence) and [journey](#verify-the-journey-evidence) checks above. Earlier builders produce partial views. Only the verified installation at `L-ODBL/CURRENT` selects a current edition. Keep source captures and historical outputs separate. Preserve older editions intact under `Archive/L-ODBL/` and keep their original manifests with them.

Check the replay receipt and logged Chrome steps in `target/test-logs/us-journeys.jsonl`. The replay checks source projections, group and individual distances at both scales, county controls, loss scenarios, all eight earlier browser layers offline and both chapters together. It verifies workforce disclosure, monthly values, year changes, county filters and navigation from a named facility. An independent calculation compares every New York origin with all eligible cremation listings in a five-day cold scenario. It checks block groups with state crossings and tracts without them. The service path checks compare the browser with CLI partitions for all six second-service inventories, test tied providers and compare Albany block groups with a separate enumeration of every qualifying pair. The road checks cover nine destination inventories, both entry rules, alternate approaches, intact and missing listings and comparisons of first and backup choices. Discovery runs the portable cases only.

Gzip and numeric library differences may change bytes across environments. Investigate a changed digest. Keep replays with the run archive after verification. For an update, preserve the previous current folder under a unique archive name on the same disk, promote only the verified new folder to the fixed path and update the edition, index and all file digests here. Check that `CURRENT` is the only atlas folder beside the top-level ODbL entry and that it contains just the four atlas files, the offline guide and ten previews above. Older builds and screenshots belong in the separate archive. Never select an edition by modification time.
