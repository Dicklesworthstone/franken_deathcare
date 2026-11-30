# audit:constants — Definitional Constants & CDC MMWR Week Oracle Audit (BD-030)

- **Bead:** `fdc-program-upi.1.32` (`BD-030`, WP-06, M0)
- **Date:** `2026-11-30` (UTC retrieval window: `2026-11-30T08:55:42Z` .. `2026-11-30T08:59:00Z`)
- **Registry:** `registries/constants.toml` (canonical BLAKE3 `3cb8fdedb497e55ef376522dd28f7e63297ae3f6fbbdceaf95d168411020c53f`)
- **MMWR Oracle:** `data/time/mmwr_oracle_2000_2030.toml` (file BLAKE3 `34076612370e80b37eaf6828b004987afa2f10b4e7ab2710c74908fa8eb05777`, global row stream BLAKE3 `ac51a6b87d51df71b4bbbf295ef1aad77a1bc9b1a93a4a44e8269d03202447c2`, 11,323 days `2000-01-01..=2030-12-31`)
- **Audited by:** PearlFrog (M0 implementation agent)
- **Check Commands:**
  - `cargo test -j 1 -p fdcare-core --test audit_constants`
  - `python3 -I scripts/audit_constants.py`
  - **Structured Log:** `target/test-logs/constants.jsonl`

## 1. Definitional Constants (`ADR-UNIT-02`, `OPEN-UNIT-1`)

Only definitional physical constants exist in `registries/constants.toml` and `fdcare-core::units::constants`. Every constant is stored as exact rational integers with zero `f64` literals in code; any constant whose primary source is `Unread` refuses conversion with `FDCARE-REF-104` (`UnregisteredConversion`, exit `3`). Non-definitional conversions arrive only via a registered `ConversionCard` inside its validity box (`104`).

| Constant ID | Exact Rational Relation | Derived Exact Bounds | Standard / Primary Source URL | Archived CAS Blob (BLAKE3) | As-Of Date | Read Status |
|---|---|---|---|---|---|---|
| `CONST-FT-TO-M` | `1 ft = 381/1250 m` (`0.3048 m`) | — | NIST SP 811 (2008 ed.) App. B.8 & B.6; FR Vol. 24, No. 128, p. 5348 (July 1, 1959) — `https://www.nist.gov/pml/special-publication-811/nist-guide-si-appendix-b-conversion-factors/nist-guide-si-appendix-b8` | `data/constants/cas/b75507ea4d028d092f41a040acdc64fd28a4416656a9268795f6b7cf56644221.bin` (`b75507ea4d028d092f41a040acdc64fd28a4416656a9268795f6b7cf56644221`) | `2026-11-30` | `Read` |
| `CONST-LB-TO-KG` | `1 lb (avoirdupois) = 45359237/100000000 kg` (`0.45359237 kg`) | — | NIST SP 811 (2008 ed.) App. B.8 & Footnote 22; FR Vol. 24, No. 128, p. 5348 (July 1, 1959) — `https://www.nist.gov/pml/special-publication-811/nist-guide-si-footnotes` | `data/constants/cas/5dbb5b266eb9f75fbdb1021cd22de4e96baa02928e106a412a9de74a497a946b.bin` (`5dbb5b266eb9f75fbdb1021cd22de4e96baa02928e106a412a9de74a497a946b`) | `2026-11-30` | `Read` |
| `CONST-DEG-F-TO-C` | `°C = (°F − 32) × 5/9` | `40 °F = 40/9 °C`; `48 °F = 80/9 °C` | NIST SP 811 (2008 ed.) App. B.8 — `https://www.nist.gov/pml/special-publication-811/nist-guide-si-appendix-b-conversion-factors/nist-guide-si-appendix-b8` | `data/constants/cas/b75507ea4d028d092f41a040acdc64fd28a4416656a9268795f6b7cf56644221.bin` (`b75507ea4d028d092f41a040acdc64fd28a4416656a9268795f6b7cf56644221`) | `2026-11-30` | `Read` |
| `CONST-DEG-C-TO-K` | `K = °C + 5463/20` (`273.15`) | `0 °C = 5463/20 K` | NIST SP 811 (2008 ed.) App. B.8 — `https://www.nist.gov/pml/special-publication-811/nist-guide-si-appendix-b-conversion-factors/nist-guide-si-appendix-b8` | `data/constants/cas/b75507ea4d028d092f41a040acdc64fd28a4416656a9268795f6b7cf56644221.bin` (`b75507ea4d028d092f41a040acdc64fd28a4416656a9268795f6b7cf56644221`) | `2026-11-30` | `Read` |

### Supporting Primary CAS Blobs Archived

| Document | URL | Archived CAS Path | BLAKE3 |
|---|---|---|---|
| NIST SP 811 Appendix B (B.1–B.7, incl. B.6 1959 yard/foot agreement) | `https://www.nist.gov/pml/special-publication-811/nist-guide-si-appendix-b-conversion-factors` | `data/constants/cas/a964e5dc675cb6a9e27d6985a2d2d10f05a071b578750bd84f18a4ee9879fc96.bin` | `a964e5dc675cb6a9e27d6985a2d2d10f05a071b578750bd84f18a4ee9879fc96` |
| NIST SP 811 Appendix B.8 (Alphabetical Conversion Factors) | `https://www.nist.gov/pml/special-publication-811/nist-guide-si-appendix-b-conversion-factors/nist-guide-si-appendix-b8` | `data/constants/cas/b75507ea4d028d092f41a040acdc64fd28a4416656a9268795f6b7cf56644221.bin` | `b75507ea4d028d092f41a040acdc64fd28a4416656a9268795f6b7cf56644221` |
| NIST SP 811 Footnotes (Footnote 22 exact avoirdupois pound) | `https://www.nist.gov/pml/special-publication-811/nist-guide-si-footnotes` | `data/constants/cas/5dbb5b266eb9f75fbdb1021cd22de4e96baa02928e106a412a9de74a497a946b.bin` | `5dbb5b266eb9f75fbdb1021cd22de4e96baa02928e106a412a9de74a497a946b` |
| NIST SP 811 Appendix D (Ref. [7: FR 1959] Federal Register citation) | `https://www.nist.gov/physical-measurement-laboratory/nist-guide-si-appendix-d` | `data/constants/cas/b3278137c5cf258f8121733d6bfae8f8026a7261bc0882aa2952779227df8749.bin` | `b3278137c5cf258f8121733d6bfae8f8026a7261bc0882aa2952779227df8749` |
| CDC NNDSS "MMWR Weeks" Overview PDF (Business Rules p. 2) | `https://ndc.services.cdc.gov/wp-content/uploads/MMWR_Week_overview.pdf` | `data/constants/cas/81c42488c173127fbc6bdd18421c9d5cf2803098262eed6bc5b5d63c951c11d1.bin` | `81c42488c173127fbc6bdd18421c9d5cf2803098262eed6bc5b5d63c951c11d1` |

## 2. Verbatim Primary Excerpts

- **NIST SP 811 App. B.6 (`a964e5dc…bin`, line 943 & 948):** "In 1959 the definition of the yard was changed to bring the U.S. yard and the yard used in other countries into agreement; see Ref. [7: FR 1959]. Since then the yard has been defined as exactly equal to 0.9144 m, and thus the foot has been defined as exactly equal to 0.3048 m." (`1 ft = 0.3048 m` exact; `381 / 1250 m`).
- **NIST SP 811 App. D (`b3278137…bin`, line 816, Ref. 07):** "Federal Register, Vol. 24, No. 128, p. 5348, July 1, 1959."
- **NIST SP 811 App. B.8 (`b75507ea…bin`, line 1831–1834):** `foot (ft)` -> `meter (m)`: bold `3.048 E-01` (exact).
- **NIST SP 811 Footnote 22 (`5dbb5b26…bin`, line 769, `#f22`):** "The exact conversion factor is 4.535 923 7 E-01. All units in Secs. B.8 and B.9 that contain the pound refer to the avoirdupois pound." (`45359237 / 100000000 kg`).
- **NIST SP 811 App. B.8 (`b75507ea…bin`, line 1566–1569):** `degree Fahrenheit (temperature) (°F)` -> `degree Celsius (°C)`: `t/°C = (t/°F - 32)/1.8` (bold `32` and `1.8` exact -> `(°F - 32) × 5/9`).
- **NIST SP 811 App. B.8 (`b75507ea…bin`, line 2338–2340):** `kelvin (K)` -> `degree Celsius (°C)`: `t/°C = T/K - 273.15` (bold `273.15` exact -> `5463 / 20`).
- **CDC NNDSS `MMWR_Week_overview.pdf` (`81c42488…bin`, p. 2):** "The first day of any MMWR week is Sunday. MMWR week numbering is sequential beginning with 1 and incrementing with each week to a maximum of 52 or 53. MMWR week #1 of an MMWR year is the first week of the year that has at least four days in the calendar year. For example, if January 1 occurs on a Sunday, Monday, Tuesday or Wednesday, the calendar week that includes January 1 would be MMWR week #1. If January 1 occurs on a Thursday, Friday, or Saturday, the calendar week that includes January 1 would be the last MMWR week of the previous year (#52 or #53). Because of this rule, December 29, 30, and 31 could potentially fall into MMWR week #1 of the following MMWR year."

## 3. OPEN Register Dispositions

### `OPEN-UNIT-1` (Pinned sources for constants)

- **Status:** `ReadAndPinned` (all 4 definitional constants in `registries/constants.toml` backed by archived NIST SP 811 primary HTML blobs in `data/constants/cas/` with verified BLAKE3 digests).
- **Fail-Closed Default Retained:** Any constant whose `read_status` is `Unread` (or whose `source` / `source_digest` fails validation) refuses conversion with `FDCARE-REF-104` (`UnregisteredConversion`, exit `3`). Zero float literals are permitted for these constants in Rust source code.

### `OPEN-TIME-1` (MMWR definition against CDC table)

- **Status:** `ReadAndPinned` (CDC NNDSS official business-rule PDF archived in CAS `81c42488…bin`, independently computed across all 11,323 days `2000-01-01..=2030-12-31` in `data/time/mmwr_oracle_2000_2030.toml` via standalone Python 3 `stdlib datetime` + `b3sum`, global BLAKE3 `ac51a6b87d51df71b4bbbf295ef1aad77a1bc9b1a93a4a44e8269d03202447c2`).
- **Fixtures Verified:** `2024-12-29` opens MMWR 2025 (53 weeks); `2026-01-02` falls in `2025-W53`; MMWR 2026 has 52 weeks; 53-week years in `2000..=2030` are `{2003, 2008, 2014, 2020, 2025}`.
- **Fail-Closed Default Retained:** Whenever `MmwrOraclePin::Absent` is supplied (unrecorded oracle digest), computed weeks refuse `FDCARE-REF-109` (`CalendarMismatch(MmwrOracleAbsent)`, exit `3`) while source-labelled MMWR weeks remain accepted. `MmwrWeek -> Month` always refuses `FDCARE-REF-102` (`SupportMismatch`, exit `3`).
