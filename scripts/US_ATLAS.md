# US deathcare atlas field guide

## Open the current edition

With the research drive mounted, open `/Volumes/USBNVME16TB/franken_deathcare/L-ODBL/CURRENT/index.html` in a current desktop browser. Look for **US · Facility networks** with **Road access**, **Service paths**, **Workforce** and **Winter lab**. Only CURRENT selects the national atlas. It works offline without a server, account or installation.

The atlas represents observations across 50 states and DC. A record can describe a feature, credential, organization or regulatory lead. Several can describe one property. An apparently empty area can have missing evidence. The strongest uses are locating records to investigate, comparing inventories and testing the sensitivity of geographic assumptions.

The owner-only derivative includes © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), ODbL 1.0, from the [Geofabrik US extract](https://download.geofabrik.de/north-america/us/us.html). Keep it under `L-ODBL`, including replays, extracts and screenshots. Preserve attribution and share-alike metadata. The derivative stays outside AssetbaseCore, the government evidence directories, Git and operational decisions. The atlas grants no execution authority.

### Verify before using

Run from the repository root. These pins identify the Road access edition with the 2026-12-19 US map and road graph, Overture Places 2026-12-16.0, 2020 population centers, Census Vintage 2025 histories, BLS employment histories from 2019 through 2025 and 2025 NOAA daily observations. A mismatch means stop and check the drive and edition before relying on the view.

```sh
base=/Volumes/USBNVME16TB/franken_deathcare
current="$base/L-ODBL/CURRENT"
index=c5335b5e3a3e844adf450dd8fce08397c9b999c037561c39e6cc4b3e4c6820c7
html=4620fafd3ead10835034a40fbb3b668d2b5fe4e76dbbca94134144cd80c68d3e
printf '%s  %s\n' "$index" "$current/index.json" "$html" "$current/index.html" | shasum -a 256 -c -
```

The same folder contains three previews. `preview.png` shows the national map, `trip.png` traces the Socorro detour and `loss.png` shows the Dallas cemetery loss. Old links to `field-atlas`, `national-atlas` or district builds are obsolete. Superseded browsers, previews and replay outputs are preserved under `run-20261220082150/Archive/` in separate government and ODbL directories. The public cemetery explorer in `us-sites-20261220T080511Z/` is part of a checksummed source capture. Keep it there alongside its records. Like the credential, licensing and historical VA readers, it answers narrower source questions.

## Ways to investigate

1. **Trace one site.** Select **All evidence** and search for `location:1` in New York. Albany Rural Cemetery has a state parcel reference and a corporation link. Inspect the public points, mapped outlines and reasons attached to each relationship. The five-mile radius includes 170 other county-assigned observations in this edition, including flagged ones. It can cross state boundaries.
2. **Test a missing marker.** In Access lab select Funeral home · OSM, United States, Block group, Any state and 10 miles. Remove the first ranked marker and inspect the alternative profiles. The origin map narrows to affected centers. Use **Restore marker** to return to the intact network. The same experiment is available from an eligible marker’s profile. Opening it from a profile resets the origin scope to national and permits state crossings.
3. **Check a disagreement.** Choose Cemetery · OSM, a one-mile radius and block groups. Switch to Cemetery · USGS. Both inventories cover centers representing 114,868,887 residents within a mile. OpenStreetMap alone covers 15,421,530 and USGS alone covers 18,865,352. Neither covers 182,293,512. Those are population weights at centers. Both inventories can satisfy the radius with different cemeteries. Shared GNIS identifiers also mean the inventories can have common source history.
4. **Find gaps worth investigating.** In **County trends** choose **National view**, then **Employer with no mapped home**. Select Marion County, FL from the ranking. Try **Share age 85+** or **Death change since 2021**. Select **View local records** to inspect the underlying evidence. A record with a county assignment links back through **Explore county history**.
5. **Test the assumptions.** Repeat the funeral-home removal and expand **See bounds**. Switch years, then change from block groups to tracts. The year changes the weights only. The markers, distances and 2020 origin populations stay fixed. To check a route, open [Road access](#road-access) and enter `350539781001`. A listing just over five miles away is more than 55 miles away by mapped roads. Then [investigate the backup](#why-is-there-only-one-trip-in-range) at a center whose first trip fits.

### Reproduce the examples from a terminal

The commands in this section use the Python standard library. Each requires the external index pin and verifies both files. Output is JSON Lines. Observation IDs are snapshot-specific.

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

The diagram and distances in the single offline page do not need these files at query time. The road audit uses the projected network and distance tables beside the original map under `L-ODBL`. Start with the verified `current` and `index` above. Check the atlas pin before reading any child pin. Keep graph and atlas replays in fresh external directories.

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

### Rebuild from the pinned capture

Use the existing external inputs. The reference build used Python 3.13.9, NumPy 2.5.5, SciPy 1.18.1, Shapely 2.2.0 and Playwright 1.56.0 with installed Chrome. Places capture and replay use PyArrow 26.0.1. For raw map extraction only, the environment also included osmium 4.4.0 and pyproj 3.8.0. Use an external scratch directory for browser profiles. Every output below requires a fresh destination.

```sh
run="$base/run-20261220082150"
map="$run/L-ODBL/us-261219"
map_pin=77186dca6954ae195e397dc6b762ed6594d89d5e206f20b0e4ddc3897e97775c
places="$run/places-261216"
places_pin=632b58863acc7047628d7db517b400db71a73b12d5a846d302bf367041dc325f
stamp=$(date -u +%Y%m%dT%H%M%SZ)
python3 -IB -Werror scripts/us_roads.py build "$run" "$map" "$map_pin" "$places" "$places_pin" "$run/L-ODBL/build-$stamp"
python3 -IB -Werror scripts/test_us_roads.py "$run" "$map" "$map_pin" "$places" "$places_pin" "$run/L-ODBL/replay-$stamp" --chrome
cmp "$run/L-ODBL/build-$stamp/index.json" "$run/L-ODBL/replay-$stamp/index.json"
cmp "$run/L-ODBL/build-$stamp/index.html" "$run/L-ODBL/replay-$stamp/index.html"
python3 -IB -Werror -m unittest discover -s scripts -p 'test_us_*.py'
```

The run contains `counties/`, `bulk/tl_2023_us_county.zip`, `rosters/`, `va-archive/`, `cenpop2020/`, `pep2025/`, `ghcn-2025/` and `qcew-2019-2025/`. The input pins are in `us_network.PINS`, `us_counties.PINS`, `us_counties.TIGER`, `us_access.FILES`, [us_demography.FILES](us_demography.py), [us_weather.FILES](us_weather.py) and [us_workforce.CAPTURE](us_workforce.py). The map pin authenticates the isolated extracted shards. The source PBF digest is in `us_osm.PBF_SHA256`. Only a fresh capture needs network access. For independent verification, use separate destinations.

```sh
python3 -IB scripts/us_access.py capture "$run/census-$stamp"
python3 -IB scripts/us_demography.py capture "$run/pep-$stamp"
python3 -IB scripts/us_places.py capture "$run/places-$stamp"
python3 -IB scripts/us_weather.py capture "$run/ghcn-check-$stamp"
python3 -IB scripts/us_workforce.py capture "$run/qcew-check-$stamp"
cmp "$run/qcew-2019-2025/index.json" "$run/qcew-check-$stamp/index.json"
```

The Places recapture transfers about 13 GB and processes one file at a time in memory. Only the projected records and manifest persist. Compare the resulting index digest against `places_pin`. NOAA revises its files over time. The weather capture refuses a change in any of the five files, including the release marker and format notes. BLS can revise earlier quarters. Preserve the original `ghcn-2025/` and `qcew-2019-2025/` for exact replay. The workforce capture rejects a changed manifest. Investigate any file or registry drift before adopting a new vintage.

Use `us_roads.py build` for the complete atlas. It reads `road-trips-261219/` beside the map and verifies its manifest against [us_roads.CAPTURE](us_roads.py). To test a fresh reproduction in that same directory tree, append `--evidence "$lane/measure-$road_stamp" "$projection_pin"` using the path and pin from the [road audit](#verify-the-road-evidence). Both copies must match the pinned edition. Earlier builders produce partial views and never select a current edition.

Check the replay receipt and logged Chrome steps in `target/test-logs/us-roads.jsonl`. The replay checks source projections, group and individual distances at both scales, county controls, loss scenarios and all eight browser layers offline. It verifies workforce disclosure, monthly values, year changes, county filters and navigation from a named facility. An independent calculation compares every New York origin with all eligible cremation listings in a five-day cold scenario. It checks block groups with state crossings and tracts without them. The service path checks compare the browser with CLI partitions for all six second-service inventories, test tied providers and compare Albany block groups with a separate enumeration of every qualifying pair. The road checks cover nine destination inventories, both entry rules, alternate approaches, intact and missing listings and comparisons of first and backup choices. Discovery runs the portable cases only.

Gzip and numeric library differences may change bytes across environments. Investigate a changed digest. Keep replays with the run archive after verification. For an update, preserve the previous current folder under a unique archive name on the same disk, promote only the verified new folder to the fixed path and update both digests here. Never select an edition by modification time.
