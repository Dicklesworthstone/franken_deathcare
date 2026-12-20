# US deathcare atlas field guide

## Open the current edition

With the research drive mounted, open `/Volumes/USBNVME16TB/franken_deathcare/L-ODBL/CURRENT/index.html` in a current desktop browser. **US · Access edition** and the **Access lab** button identify this view. The page reads compressed local blocks using the browser’s gzip decoder. It works offline. There is no server, account or installation step.

The atlas represents observations across 50 states and DC. A record can describe a feature, credential, organization or regulatory lead. Several can describe one property. An apparently empty area can have missing evidence. The strongest uses are locating records to investigate, comparing inventories and testing the sensitivity of geographic assumptions.

The owner-only derivative includes © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), ODbL 1.0, from the [Geofabrik US extract](https://download.geofabrik.de/north-america/us/us.html). Keep it under `L-ODBL`, including replays, extracts and screenshots. Preserve attribution and share-alike metadata. The derivative stays outside AssetbaseCore, the government evidence directories, Git and operational decisions. The atlas grants no execution authority.

### Verify before using

Run from the repository root. These pins identify the access edition with a 2026-12-19 map and 2020 population. A mismatch means stop and check the drive and edition before relying on the view.

```sh
base=/Volumes/USBNVME16TB/franken_deathcare
current="$base/L-ODBL/CURRENT"
index=c580ba73b4741be00d01dc33e8202c36daf4e1ed3f75d3c8c6fac2c03b666f2f
html=cb7b0ad369fd4da7ce0f4f39809ced3478cf5c12f71de863176f38fce443eeb5
printf '%s  %s\n' "$index" "$current/index.json" "$html" "$current/index.html" | shasum -a 256 -c -
```

Only `CURRENT` is authoritative. Old links to `field-atlas`, `national-atlas` or district builds are obsolete. Superseded browsers, previews and replay outputs are preserved under `run-20261220082150/Archive/` in separate government and ODbL directories. The specialized credential, licensing and historical VA readers remain beside their original evidence. They answer narrower questions. They do not select a national edition.

## Three ways to investigate

1. **Trace one site.** Search all evidence for `location:1` in New York. Albany Rural Cemetery has a state parcel reference and a corporation link. Inspect the public points, mapped outlines, and reasons attached to each relationship. The five-mile radius includes 115 other county-assigned observations in this edition, including flagged ones. It can cross state boundaries.
2. **Test a missing marker.** In Access lab select Funeral home, United States, Block group, Any state and 10 miles. Remove the first ranked marker and inspect the alternative profiles. The origin map narrows to affected centers. Use **Restore marker** to return to the intact network. The same experiment is available from an eligible marker’s profile. Opening it from a profile resets the origin scope to national and permits state crossings.
3. **Check a disagreement.** Choose Cemetery · OSM, a one-mile radius and block groups. Switch to Cemetery · USGS. Both inventories cover centers representing 114,868,887 residents within a mile. OpenStreetMap alone covers 15,421,530 and USGS alone covers 18,865,352. Neither covers 182,293,512. Those are population weights at centers. Both inventories can satisfy the radius with different cemeteries. Shared GNIS identifiers also mean the inventories can have common source history.

### Reproduce the examples from a terminal

The read-only commands use the Python standard library. Each requires the external index pin and verifies both files. Output is JSON Lines. Observation IDs are snapshot-specific.

```sh
python3 -IB scripts/us_network.py find "$current" "$index" --id location:1 --radius-miles 5
python3 -IB scripts/us_access.py scenario "$current" "$index" funeral_home --remove osm:w:220487817
python3 -IB scripts/us_access.py scenario "$current" "$index" funeral_home --level TR --remove osm:w:220487817
python3 -IB scripts/us_access.py scenario "$current" "$index" crematorium --same-state
python3 -IB scripts/us_access.py scenario "$current" "$index" cemetery --miles 1
python3 -IB scripts/us_access.py scenario "$current" "$index" usgs_cemetery --level TR --area 36001 --miles 1
```

`--area` accepts US, a two-letter state abbreviation, five-digit 2020 county FIPS or a populated 11-digit tract or 12-digit block-group GEOID at the selected resolution. Leading zeroes matter. `--miles` accepts a positive threshold up to 500. A county selection filters origins only. The state constraint applies to destinations. Each removal excludes one observation of the selected role. An absent or ineligible ID fails. A valid marker with no nearest origins has zero impact.

## What the experiment computes

[Census mean centers of population](https://www.census.gov/geographies/reference-files/2020/geo/2020-centers-population.html) provide resident weights and representative coordinates. The loader verifies the five files by SHA-256, checks key widths and uniqueness, and reconciles resident counts at every parent, including zeroes. It separates Puerto Rico before checking the national total. The 331,449,281 residents reconcile through 51 state equivalents and 3,143 original 2020 counties. The atlas uses 3,144 TIGER/Line 2023 county equivalents for facilities and employer controls. A change such as Connecticut’s reporting geography is never handled by assuming the two sets of county codes coincide.

| Census representation | Included areas | Zero population | Modeled origins |
|---|---:|---:|---:|
| Block groups (BG) | 239,780 | 1,343 | 238,437 |
| Tracts (TR) | 84,414 | 566 | 83,848 |

Each populated origin assigns its full population to the nearest eligible marker. There are four destination inventories.

| Destination | Eligible markers | Selection |
|---|---:|---|
| Funeral home | 5,813 | OpenStreetMap funeral home role |
| Crematory | 199 | OpenStreetMap crematorium role |
| Cemetery · OSM | 186,786 | OpenStreetMap cemetery role |
| Cemetery · USGS | 187,790 | State-consistent USGS cemetery interiors |

All four require a clear county interior. An angular screen of 0.0001° identifies boundary cases. It does not bound positional error. OpenStreetMap markers with review flags, including animal, lifecycle or tagged-member concerns, are excluded. A polygon contributes a representative interior point of its largest component. It may be far from an entrance. USGS points remain independent observations in the calculation, including points with no corresponding outline. The cemetery comparison always uses both **intact** inventories under the chosen border rule.

The search ranks unit-sphere chord distances and converts them to great-circle metres with radius 6,371,008.8 m. Ties to a micrometre break by observation ID. Distances are stored to the nearest metre. A mile is 1,609.344 m. The threshold is inclusive. For each origin, scale and inventory the file stores the closest two distinct observations nationwide and the closest two in the origin state. Co-located records stay separate. The first available marker wins. Removing it selects the runner-up if available. The page and CLI can evaluate every single-marker loss without rerunning a spatial search. Multiple simultaneous closures require additional neighbors and are outside this model.

- **Within + beyond + no match** equals the selected population. No match remains visible even when the distance mean falls after a constraint. The mean and 90th percentile weight assigned residents only. The percentile is the first distance reaching 90% of that weight.
- **Exposed** counts residents whose nearest marker is removed under the selected policy. Reassigned residents plus those losing a match equal exposed residents. **Newly out** counts only those previously within range and now beyond it or unmatched.
- **Across state lines** uses the destination after any removal. **Constrained** compares intact first choices across the two border rules. Neither is a prediction of actual travel.
- **Rank** orders independent single removals by newly outside population, then exposed population, then ID. The first 20 appear. Rows are alternatives, so summing their impacts has no multi-removal interpretation.

### A useful warning from the data

The leading ten-mile funeral-home experiment removes a marker in Fort Bend County, TX. Its 2023 county control reports 11 employer establishments under NAICS 812210 while the map has one funeral-home marker. Its single removal puts 538,063 modeled residents newly outside ten miles using block groups and 546,915 using tracts. This large result is a reason to research missing establishments. It cannot establish a business’s customers, share or criticality. Across the US, 373 counties report funeral-service employers without a mapped home. A missing Census row remains unknown. Business establishments, licenses and map features have different units and vintages.

At national scale, 9,782,758 residents have a nearest mapped funeral-home marker across a state line using block groups. Requiring an in-state crematory leaves 14,349,147 residents without a marker. Sparse tagging, duplicates and historic features affect the result. There are no road times, ferry schedules, legal restrictions, deaths, preferences, ownership networks, opening hours, capacity constraints, verified current operations or remaining grave inventory in these assignments.

## Evidence and rebuild

`index.json` records the input hashes, source metadata, category counts and HTML digest. The atlas combines **400,073 observations** and **158,578 pairs of related records**. Counts by role overlap. Source counts below are disjoint.

| Layer | Observations | Meaning and lineage |
|---|---:|---|
| OpenStreetMap | 193,866 | [us_osm.py](us_osm.py) filters the dated US PBF, retaining map tags, outlines and review flags. Geodesic mapped area subtracts holes. It does not measure usable acreage. |
| USGS | 187,992 | [us_sites.py](us_sites.py) retains cemetery points, identifiers and possible duplicates. |
| New York | 1,767 locations and 1,945 corporations | Registration references, parcel strings and possible point matches have distinct link reasons. |
| CT and CO | 860 | [us_boards.py](us_boards.py) retains business credential histories. Status and date evidence do not establish current authority. |
| EPA | 3,642 | [us_facilities.py](us_facilities.py) extracts ECHO regulatory leads. Air programs and industry codes require review. |
| IRS | 9,832 | [us_markets.py](us_markets.py) retains organization-level reports separately from county employer controls. No amount is assigned to a site. |
| VA | 169 | [us_va_cemeteries.py](us_va_cemeteries.py) preserves historical inventory and grouped locator evidence. Space labels are historical. |

[us_counties.py](us_counties.py) assigns clear interiors with full TIGER boundaries. Browser outlines are simplified. [us_network.py](us_network.py) retains competing symmetric evidence links from point containment, shared identifiers, registration, membership, names and addresses. It also stores proximity links for inspection. [us_access.py](us_access.py) adds the access layer to that same build. Its [browser fragment](us_access.html) loads only the selected resolution and inventories on demand. Source 4.19 remains **provisional (P)**. The reader uses the pinned Census tables only. It does not geocode resident addresses.

### Rebuild from the pinned capture

Use the existing external inputs. The reference build used Python 3.13.9, NumPy 2.5.5, SciPy 1.18.1, Shapely 2.2.0 and Playwright 1.56.0 with installed Chrome. For raw map extraction only, the environment also included osmium 4.4.0 and pyproj 3.8.0. Use an external scratch directory for browser profiles. Every output below requires a fresh destination.

```sh
run="$base/run-20261220082150"
map="$run/L-ODBL/us-261219"
map_pin=77186dca6954ae195e397dc6b762ed6594d89d5e206f20b0e4ddc3897e97775c
stamp=$(date -u +%Y%m%dT%H%M%SZ)
python3 -IB -Werror scripts/us_access.py build "$run" "$map" "$map_pin" "$run/L-ODBL/build-$stamp"
python3 -IB -Werror scripts/test_us_access.py "$run" "$map" "$map_pin" "$run/L-ODBL/replay-$stamp" --chrome
python3 -IB -Werror -m unittest discover -s scripts -p 'test_us_*.py'
```

The run contains `counties/`, `bulk/tl_2023_us_county.zip`, `rosters/`, `va-archive/` and `cenpop2020/`. The index pins are in `us_network.PINS`, `us_counties.PINS`, `us_counties.TIGER` and `us_access.FILES`. The map pin authenticates the isolated extracted shards. The source PBF digest is in `us_osm.PBF_SHA256`. Only a fresh capture needs network access. To reproduce the five population tables separately use `python3 -IB scripts/us_access.py capture "$run/census-$stamp"`. File or registry drift fails verification. Investigate changes before adopting a new vintage.

Check the replay receipt against the candidate, the CLI results against independent distances and the logged Chrome steps in `target/test-logs/us-access.jsonl`. Discovery runs the portable cases only. Gzip and numeric library differences may change bytes across environments. A changed digest needs investigation. Keep replays with the run archive after verification. For an update, preserve the previous current folder under a unique archive name on the same disk, promote only the verified new folder to the fixed path and update both digests here. Never select an edition by modification time.
