# US establishment records

Open either reader directly from the mounted research drive. They work offline. Both are for source research only. The [road atlas](US_ATLAS.md) has a different purpose and its own current edition. These readers confer no authority in the simulation or in the real world.

| Reader | Open this file |
|---|---|
| US establishment records | `/Volumes/USBNVME16TB/franken_deathcare/run-20261220082150/establishment-research/index.html` |
| Illinois cemetery register | `/Volumes/USBNVME16TB/franken_deathcare/run-20261220082150/L-ODBL/illinois-cemetery-credentials/index.html` |

Use the first reader for Connecticut and Colorado credentials, New York public cemetery corporations, EPA observations and the 51-jurisdiction gap analysis. Use the second for the Illinois Department of Financial and Professional Regulation [Professional Licensing register](https://data.illinois.gov/Business-and-Workforce/Professional-Licensing/pzzh-kp68). Keep that reader, its source capture and all extracts and screenshots in **L-ODBL** with attribution to Illinois IDFPR and [Open Database License 1.0](https://opendatacommons.org/licenses/odbl/1-0/) share-alike terms. No Illinois register rows enter the first reader.

## Start with a question

**Which Colorado credentials list several services together?** Open **Colorado services**. Choose **Transport + refrigeration** for 301 numbers. Choose **Transport + refrigeration + embalming + cremation** for 84. Of the 84, 71 are FES, 10 are FH and 3 are CM. Choose **Inspect matching credentials** and set **Review reason** to **Past listed expiration**. That leaves 19. Six of the 19 have an active marker. The reader preserves both statements. It cannot tell whether those businesses operate today.

Each checkbox requires the exact publisher label on the same source row as all the others. Each number counts once within its class. The other table rows show the effect of adding their label to the selection. Counts across rows overlap. Fourteen labels occur on 407 of 410 Colorado numbers. Three numbers have no reported specialty. The earlier capture did not request that column at all. Keep primary and secondary labels separate. The general natural reduction field and the primary-license field for natural reduction have different wording and no common credential in this capture.

**Did a business open or change its name?** Start with **Class added to query**. The 194 additional Colorado numbers came from expanding the query to two classes. Every one has a published status of expired, cancelled, revoked or voluntarily surrendered. Neither a new result nor a disappearance establishes a business opening or closure. Look at the two capture dates, the original name and any DBA. A search covers current and earlier labels, numbers, localities and source IDs. **Source fields and row references** exposes the exact evidence and identifiers.

**Did two businesses share premises at the same time?** Choose **Shared street and city** and open a linked Connecticut filing. The reader compares the reported effective or renewal date through expiration for the selected and linked terms. Among 417 Connecticut pairs, 265 date ranges are separate, 133 overlap on multiple dates and one shares a single date. Another 18 cannot be compared. The reader withholds a comparison for an unnumbered filing, an incomplete or reversed range, multiple term versions or a filing marked in error. A past expiration with an active marker remains visible even when the date range is usable. An overlap cannot establish simultaneous operation.

Colorado and Illinois have weaker leads from an exact normalized business or trade label in the same city. Colorado has 43 such pairs. No match uses ZIP alone. Normalization folds case and spacing and treats punctuation as separators. Each link keeps both records. Neither a match nor a shared property establishes succession.

**What does a repeated row mean?** Choose **Different action entries**. In Colorado the 606 rows describe 410 numbers. All 70 numbers with repeated term fields have differences in the published action entries. The 327 rows bearing action labels refer to 131 numbers, and 58 of the rows give an end date. Several rows can concern one case. A charge, order and termination convey different information. Missing end dates leave duration unknown. No case narrative, personal licensee field or disciplinary reason is collected.

**What do exemptions mean in this data?** In the Illinois reader, compare **Full exemption category**, **Partial exemption category**, **Conditions or probation** and **Ownership change reported**. The [IDFPR categories](https://idfpr.illinois.gov/profs/cemetery.html) distinguish a cemetery authority from the two kinds of exemption. Each keeps its own class, number, dates, business and trade labels. The reader makes no determination about legal obligations or available services.

**What happened to a New York cemetery corporation?** Follow a **Takeover reference**. The state reports 18 references in the [corporation file](https://data.ny.gov/resource/5wzh-jq4n.json). Follow each in either direction. The 1,945 corporations have 1,767 [location rows](https://data.ny.gov/resource/bvve-d2q8.json) for 1,732 distinct CEMIDs. Of the corporations, 213 have no location in the companion file and 21 have more than one. The 48 crematory markers describe corporations. A marker cannot identify a particular installation at a particular location. The reader keeps abandoned, dissolved and other statuses and preserves the original timestamps behind their civil dates.

**How can a facility have a last inspection date and a zero count?** Choose **Date with zero recent count**. The [EPA ECHO Exporter](https://echo.epa.gov/tools/data-downloads#exporter) includes historical last dates and separate counts covering 20 completed quarters plus the partial quarter at refresh. The [field dictionary](https://echo.epa.gov/system/files/echo_exporter_columns_7-16-2025_0.xlsx) distinguishes inspections and program evaluations. Air evaluations may include off-site work. Environmental activity supplies no funeral-board inspection date.

The December 13 Exporter was captured December 20. Of 3,642 in-scope candidate registry rows, 1,398 have a last date, 786 of those have a zero window count and 612 have a positive count. The other 2,244 rows have no last date. Federal and state dates can both exist on one row. The selection uses NAICS 812210 or 812220, SIC 7261 or 6553, or a name term. The 385 names with possible animal-service terms remain flagged. Nine territory rows and 70 unresolved records stay outside this reader. The original selection and the inspection fields must agree on the Exporter row and registry ID. No address or business name joins an environmental record to a license.

## Where the evidence stops

The national reader contains 6,641 observations. Its 1,054 credential histories, 1,945 corporations and 3,642 environmental records have different units. The same property can occur in more than one source. The underlying exports do not supply state funeral-board inspection histories. The program makes no inference about present permission, compliance, prices, capacity, consumer suitability or market share.

**State gaps** ranks the 49 jurisdictions without a numbered funeral roster by 2023 funeral employer establishments, breaking ties by state code. Each state and DC retain source row references. Their counts reconcile independently to [County Business Patterns](https://www.census.gov/programs-surveys/cbp.html) national totals of 15,183 funeral service employer establishments (812210) and 5,049 cemetery and crematory employer establishments (812220). The comparison uses all legal forms within each industry. It never divides licenses by employer counts.

| Priority | State | 812210 | 812220 | Why the funeral roster is absent |
|---:|---|---:|---:|---|
| 1 | NY | 1,027 | 411 | The public cemetery register answers a different question. The mortuary source is internal aggregate only. |
| 2 | TX | 982 | 282 | The reports yield internal aggregates. A human handles the paid list. |
| 3 | PA | 966 | 496 | Individual PALS lookup only in the catalog. |
| 4 | CA | 794 | 287 | List and search sources have restricted reuse. |
| 5 | OH | 784 | 255 | The eLicense lookup requires human review. |
| 6 | IL | 743 | 233 | The separate share-alike register describes cemeteries. PLACE is a lookup. |
| 7 | FL | 645 | 219 | Lists require a human request. |

North Carolina also needs a human records request. The [project catalog](../planning/research/R6_public_data_catalog.csv) records an HTTP 403 on the Minnesota roster, whose verification remains provisional. The reader gives access notes for the remaining mapped jurisdictions and explicitly marks the 33 without a mapped state roster. A blank roster conveys missing evidence. No login, payment, CAPTCHA, individual lookup enumeration or directory scraping is part of this workflow. Keep NY DOH and Texas report summaries in the separate internal [regulator totals tool](us_regulator_totals.py) under R-08. Neither reader ingests restricted rows or aggregates.

## How to read a credential

The issuer, class and number form the credential key. A Connecticut bare class code such as `FH` contributes to the publisher’s distinct-code count but supplies no number. Each such filing stays separate and its state credential ID supports comparisons across dates. A source row ID can change at refresh. Page references use zero-based offsets and one-based positions.

| Source and local day | Projection | Page sizes | Numbered credentials |
|---|---|---|---|
| [Connecticut](https://data.ct.gov/Business/State-Licenses-and-Credentials/ngch-56tr) · December 22, 2026 | In-state business, company or corporation, business name required. FH and CREM only. | 500 + 144 | 613 FH and 25 CREM. Five FH and one CREM filings have no number. |
| [Colorado DORA](https://data.colorado.gov/Regulations/Professional-and-Occupational-Licenses-in-Colorado/7s5z-vewr/about_data) · December 21, 2026 | In-state FES, FH or CM with entity name. First, middle and last names, suffix, title and degrees must be null. | 500 + 106 | 216 FES, 166 FH and 28 CM. |
| Illinois IDFPR · December 21, 2026 | In-state Cemetery Oversight business with a nonblank business name. Title, personal names, prefix and suffix must be blank or absent. Only authority, full exemption and partial exemption classes. | See **Sources & dates** in the Illinois reader. | Class counts and independent action counts stay with that reader. |

The dates differ because the board snapshots use local time in New York, Denver and Chicago. All three were acquired December 22 UTC. [Colorado’s license-type directory](https://data.colorado.gov/Business/Professional-and-Occupational-License-Types-for-Co/349y-twqi) lists FH and CM as business types and CRM as an individual cremationist. The December 20 archive’s business query returned no CRM rows. Replay preserves that exact historical query. New requests exclude CRM. A generic FES class by itself supplies no specialty.

**Sources & dates** exposes the exact filters, metadata revision, capture timestamps, page lengths, hashes and grouped counts. The business adapters include all statuses, with no recency cutoff. New captures check the license and data revision before and after pagination, reconcile class totals and distinct raw codes twice, and check the returned rows against independent class-by-status and class-by-action or reason counts. Colorado adds a class-by-specialty-list census. The 87 groups include empty specialty fields. A truncated page, repeated source ID, unexpected field, changed revision or unknown action or specialty label fails replay.

The December 20 baseline and later captures have 860 matching credential records. The shared credential fields are unchanged on those records. Reordering a page, adding a specialty column or attaching action history does not create a renewal. For a single numbered version in each capture, the reader marks a later term only when the start and expiration both advance in a coherent date order. It preserves conflicting versions, earlier-only and later-only observations and former names. These cases are exercised with constructed test inputs. The two real captures do not demonstrate a renewal or name change.

Connecticut supplies its own active field. Colorado uses `Active` and `Active - With Conditions`. Illinois uses `ACTIVE` and separately flags probation. Dates strictly before the local observation day count as past expiration. Missing dates stay unknown. The two-state credential set contains 533 numbers past expiration, including 18 with conflicting active markers. The evidence does not override the publisher’s status or infer a legal outcome.

## Verify the installed readers

Use Python 3.11 or newer with the IANA time zones available. From the repository root, set the following shell variables. The pinned index binds each HTML page to its records, provenance and rendering code. The verifier also checks the current source catalog and exclusions.

```sh
root=/Volumes/USBNVME16TB/franken_deathcare
run="$root/run-20261220082150"
view="$run/establishment-research"
il="$run/L-ODBL/illinois-cemetery-credentials"
index=4acd02161fed644945621cb4503fe84e69cd835ea08834854149d263ed5459c0
il_index=b2deac98531252779c5be604189298e289576f1064ec696319b3a39232c4468b
python3 -IB scripts/us_board_history.py verify "$view" "$index"
python3 -IB scripts/us_board_history.py verify "$il" "$il_index"
```

The US HTML SHA-256 is `03b88c8a54571b083ed9479f44aad00eee1a90b431d8c6e08bd2e15d1a82e687`. The Illinois HTML SHA-256 is `bceb5f5c19a9b8f22cccdb92c85a7f7b54a5bd141e39da40161659a8afafcc7b`.

These commands work without a network. The `states` and `show` commands emit one JSON object per line. Use `--id` with the full ID from a record, or `--query` for a partial name, locality or number. The `services` command returns totals, class splits and counts by additional specialty. Multiple `--specialty` options require all listed fields on one row.

```sh
python3 -IB scripts/us_board_history.py states "$view" "$index" --state NY
python3 -IB scripts/us_board_history.py show "$view" "$index" --state CT --flag no_license_number
python3 -IB scripts/us_board_history.py show "$view" "$index" --source 3.01 --flag takeover_reference
python3 -IB scripts/us_board_history.py show "$view" "$index" --state PA --source 6.01 --flag date_with_zero_window
python3 -IB scripts/us_board_history.py services "$view" "$index" \
  --specialty 'Primary Lic Transporting' --specialty 'Primary Lic Refrigerating'
python3 -IB scripts/us_board_history.py show "$view" "$index" --flag past_expiration \
  --specialty 'Primary Lic Transporting' --specialty 'Primary Lic Refrigerating' \
  --specialty 'Primary Lic Embalming' --specialty 'Primary Lic Cremating'
```

Inspect the Illinois output only on the owner system. Preserve its attribution and share-alike terms if saving any extracts in the dedicated directory.

```sh
python3 -IB scripts/us_board_history.py show "$il" "$il_index" --flag ownership_marker
```

## Reproduce the evidence

The following inputs are fixed. The December 20 business capture remains at its original path. Older standalone licensing pages are historical evidence under `Archive/government/board-history-fdc153-261222/`. Use the two entry points at the top of this guide. The original cemetery explorer remains in its separately checksummed capture.

```sh
sites="$root/us-sites-20261220T080511Z"
prior="$run/business-credentials"
prior_pin=48c7a6bdc137fa5f8447bf57500596f5c0a15e3c6ebdab6c6fef5666f5d550a8
latest="$run/boards-fdc153-scope-261222"
latest_pin=b995d578c276dc9c113b430cb3e32cfa766b1b03992cef336af01c7b108a63cb
inspections="$run/echo-inspection-dates-261213"
inspection_pin=748d42325adf1f694323faeb0ac56a57d1db956881713384d18edd94affa802c
il_source="$run/L-ODBL/boards-fdc153-events-261222"
il_source_pin=965056acfbc1d160eab0f83c02f925f5afdb407bfc819125ee0a4c6dd9bda644
```

The New York and Census files come from the same manifest, SHA-256 `4c9742d6797641a31fc8eb643316d4ac98c2fa7003b9c849e09252601965a098`. The EPA command uses the original ZIP under `bulk/`, SHA-256 `6604c4190c130e8a0bc3d9e28cbd9009f8bb2bc50f0a77a81d76dde568999f95`, and the existing selection under `facilities/`. It streams the archive without expanding the entire CSV to disk. The inspection projection is already available at the path above.

Use fresh external directories, leave earlier inputs intact and compare both returned digests with the installed pins. The Illinois destination must be a direct child of `L-ODBL`. The verification commands refuse the installed road atlas, the internal lane and mixed storage paths.

```sh
stamp=$(date -u +%Y%m%dT%H%M%SZ)
archive="$run/Archive/government/board-history-fdc153-261222"
python3 -IB scripts/us_board_inspections.py "$run" "$archive/inspection-$stamp"
python3 -IB scripts/us_board_history.py build "$run" "$sites" "$inspections" "$inspection_pin" \
  "$prior" "$prior_pin" "$latest" "$latest_pin" "$archive/reader-$stamp"
python3 -IB scripts/us_board_history.py illinois "$il_source" "$il_source_pin" \
  "$run/L-ODBL/il-replay-$stamp"
```

For a new vintage, only the following two commands contact the board publishers. They use bounded, filtered Socrata queries with no sign-in or redirects. Supply the emitted capture digests to a new build. Compare the new credential capture with the previous one in chronological order. Keep the new source dates, counts, unknowns and hashes separate from this edition.

```sh
python3 -IB scripts/us_boards.py capture "$run/boards-$stamp"
python3 -IB scripts/us_boards.py capture --illinois "$run/L-ODBL/boards-$stamp"
```

## Test the readers

The portable tests run with no arguments. Real replays use the same inputs and pins as the reader. The browser checks need the Python Playwright package, installed Chrome and `BIG_SCRATCH` on external storage. They use fresh offline profiles and test both wide and narrow views. The shared harness logs step outcomes and result digests under `target/test-logs/`. Preserve earlier logs before repeating a run.

The US replay checks all 16,384 selections of the 14 Colorado specialty labels. It enumerates subsets of each original source row before counting distinct class and number pairs. In this edition 1,638 selections have matches, including the empty selection. The other 14,746 have none. The browser test uses the checkboxes to reproduce all 61 distinct lists in the source, including the empty list, and checks the counts for adding each label.

On macOS, keep [the test launcher](us_headless_chrome.py) executable. A crash-reporting helper can keep Chrome’s error stream open after Chrome exits. Playwright waits for [the child’s streams to close](https://nodejs.org/api/child_process.html#event-close). The launcher saves diagnostics in a private `chrome.stderr` beside each fresh profile, inside `L-ODBL` for Illinois. The test checks browser shutdown and fails on page or console errors.

```sh
python3 -IB -Werror scripts/test_us_board_history.py
python3 -IB -Werror scripts/test_us_board_history.py extract "$run" "$archive/extract-test-$stamp"
python3 -IB -Werror scripts/test_us_board_history.py build "$run" "$sites" "$inspections" "$inspection_pin" \
  "$prior" "$prior_pin" "$latest" "$latest_pin" "$archive/reader-test-$stamp"
python3 -IB -Werror scripts/test_us_board_history.py illinois "$il_source" "$il_source_pin" \
  "$run/L-ODBL/il-test-$stamp"
timeout -k 20 180 python3 -IB -Werror scripts/test_us_board_history_browser.py "$view" "$index"
timeout -k 20 180 python3 -IB -Werror scripts/test_us_board_history_browser.py "$il" "$il_index"
```
