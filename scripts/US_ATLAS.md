# US deathcare atlas field guide

## Open the current edition

With the research drive mounted, open `/Volumes/USBNVME16TB/franken_deathcare/L-ODBL/CURRENT/index.html` in a current desktop browser. Look for **US · Facility networks** and **Winter lab**. Only CURRENT selects the national atlas. It works offline without a server, account or installation.

The atlas represents observations across 50 states and DC. A record can describe a feature, credential, organization or regulatory lead. Several can describe one property. An apparently empty area can have missing evidence. The strongest uses are locating records to investigate, comparing inventories and testing the sensitivity of geographic assumptions.

The owner-only derivative includes © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), ODbL 1.0, from the [Geofabrik US extract](https://download.geofabrik.de/north-america/us/us.html). Keep it under `L-ODBL`, including replays, extracts and screenshots. Preserve attribution and share-alike metadata. The derivative stays outside AssetbaseCore, the government evidence directories, Git and operational decisions. The atlas grants no execution authority.

### Verify before using

Run from the repository root. These pins identify the edition with 2025 NOAA daily observations, Overture Places 2026-12-16.0, a 2026-12-19 map, 2020 population centers and Census Vintage 2025 histories. A mismatch means stop and check the drive and edition before relying on the view.

```sh
base=/Volumes/USBNVME16TB/franken_deathcare
current="$base/L-ODBL/CURRENT"
index=fc25b02fb8b3d24a676073f64d416f5cf0294458e9ea64de47bf6ae20bcd973b
html=7d226d9b6cb7d6405f832db55d6a268b2e8b2f0c0a93f442644447ee6029ecf6
printf '%s  %s\n' "$index" "$current/index.json" "$html" "$current/index.html" | shasum -a 256 -c -
```

Only `CURRENT` is authoritative. Old links to `field-atlas`, `national-atlas` or district builds are obsolete. Superseded browsers, previews and replay outputs are preserved under `run-20261220082150/Archive/` in separate government and ODbL directories. The specialized credential, licensing and historical VA readers remain beside their original evidence. They answer narrower questions. They do not select a national edition.

## Ways to investigate

1. **Trace one site.** Select **All evidence** and search for `location:1` in New York. Albany Rural Cemetery has a state parcel reference and a corporation link. Inspect the public points, mapped outlines and reasons attached to each relationship. The five-mile radius includes 170 other county-assigned observations in this edition, including flagged ones. It can cross state boundaries.
2. **Test a missing marker.** In Access lab select Funeral home · OSM, United States, Block group, Any state and 10 miles. Remove the first ranked marker and inspect the alternative profiles. The origin map narrows to affected centers. Use **Restore marker** to return to the intact network. The same experiment is available from an eligible marker’s profile. Opening it from a profile resets the origin scope to national and permits state crossings.
3. **Check a disagreement.** Choose Cemetery · OSM, a one-mile radius and block groups. Switch to Cemetery · USGS. Both inventories cover centers representing 114,868,887 residents within a mile. OpenStreetMap alone covers 15,421,530 and USGS alone covers 18,865,352. Neither covers 182,293,512. Those are population weights at centers. Both inventories can satisfy the radius with different cemeteries. Shared GNIS identifiers also mean the inventories can have common source history.
4. **Find gaps worth investigating.** In **County trends** choose **National view**, then **Employer with no mapped home**. Select Marion County, FL from the ranking. Try **Share age 85+** or **Death change since 2021**. Select **View local records** to inspect the underlying evidence. A record with a county assignment links back through **Explore county history**.
5. **Test the assumptions.** Repeat the funeral-home removal and expand **See bounds**. Switch years, then change from block groups to tracts. The year changes the weights only. The markers, distances and 2020 origin populations stay fixed.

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

### Rebuild from the pinned capture

Use the existing external inputs. The reference build used Python 3.13.9, NumPy 2.5.5, SciPy 1.18.1, Shapely 2.2.0 and Playwright 1.56.0 with installed Chrome. Places capture and replay use PyArrow 26.0.1. For raw map extraction only, the environment also included osmium 4.4.0 and pyproj 3.8.0. Use an external scratch directory for browser profiles. Every output below requires a fresh destination.

```sh
run="$base/run-20261220082150"
map="$run/L-ODBL/us-261219"
map_pin=77186dca6954ae195e397dc6b762ed6594d89d5e206f20b0e4ddc3897e97775c
places="$run/places-261216"
places_pin=632b58863acc7047628d7db517b400db71a73b12d5a846d302bf367041dc325f
stamp=$(date -u +%Y%m%dT%H%M%SZ)
python3 -IB -Werror scripts/us_weather.py build "$run" "$map" "$map_pin" "$places" "$places_pin" "$run/L-ODBL/build-$stamp"
python3 -IB -Werror scripts/test_us_weather.py "$run" "$map" "$map_pin" "$places" "$places_pin" "$run/L-ODBL/replay-$stamp" --chrome
cmp "$run/L-ODBL/build-$stamp/index.json" "$run/L-ODBL/replay-$stamp/index.json"
cmp "$run/L-ODBL/build-$stamp/index.html" "$run/L-ODBL/replay-$stamp/index.html"
python3 -IB -Werror -m unittest discover -s scripts -p 'test_us_*.py'
```

The run contains `counties/`, `bulk/tl_2023_us_county.zip`, `rosters/`, `va-archive/`, `cenpop2020/`, `pep2025/` and `ghcn-2025/`. The input pins are in `us_network.PINS`, `us_counties.PINS`, `us_counties.TIGER`, `us_access.FILES`, [us_demography.FILES](us_demography.py) and [us_weather.FILES](us_weather.py). The map pin authenticates the isolated extracted shards. The source PBF digest is in `us_osm.PBF_SHA256`. Only a fresh capture needs network access. For independent verification, use separate destinations.

```sh
python3 -IB scripts/us_access.py capture "$run/census-$stamp"
python3 -IB scripts/us_demography.py capture "$run/pep-$stamp"
python3 -IB scripts/us_places.py capture "$run/places-$stamp"
python3 -IB scripts/us_weather.py capture "$run/ghcn-check-$stamp"
```

The Places recapture transfers about 13 GB and processes one file at a time in memory. Only the projected records and manifest persist. Compare the resulting index digest against `places_pin`. NOAA revises its files over time. The weather capture refuses a change in any of the five files, including the release marker and format notes. Preserve the original `ghcn-2025/` for exact replay. Investigate any file or registry drift before adopting a new vintage. Use `us_weather.py build` for the complete atlas. Earlier builders produce partial views and never select a current edition.

Check the replay receipt and logged Chrome steps in `target/test-logs/us-weather.jsonl`. The replay checks source projections, group and individual distances at both scales, county controls, loss scenarios and all five browser layers offline. An independent calculation compares every New York origin with all eligible cremation listings in a five-day cold scenario. It checks block groups with state crossings and tracts without them. Discovery runs the portable cases only.

Gzip and numeric library differences may change bytes across environments. Investigate a changed digest. Keep replays with the run archive after verification. For an update, preserve the previous current folder under a unique archive name on the same disk, promote only the verified new folder to the fixed path and update both digests here. Never select an edition by modification time.
