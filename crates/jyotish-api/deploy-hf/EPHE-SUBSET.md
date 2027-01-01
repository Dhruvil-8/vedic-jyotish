# Ephemeris subset notes (HF Space)

The Space image bundles exactly two Swiss Ephemeris data files. This
note records what they are, how big they are (re-measured on this
machine at prep time, 2026-12-11), where to copy them from at Space
assembly time, and the limits of the subset. No `.se1` data is copied
into the vedic-jyotish repository by this prep package; the files are
placed into the Space repo's `ephe/` directory during the sync steps in
`README-HF.md`.

## Files and measured sizes

Source directory at the repository root:
`ephe/`

| File | Covers | Bytes |
|---|---|---:|
| `sepl_18.se1` (planets) | 1800-2399 CE | 484,055 |
| `semo_18.se1` (Moon) | 1800-2399 CE | 1,304,771 |
| **Total** | | **1,788,826 (1.71 MiB)** |

Segment naming (Astrodienst Swiss Ephemeris documentation): each
`sepl_NN`/`semo_NN` pair covers 600 years (`_00` = 1 BCE-599 CE,
`_06` = 600-1199 CE, `_12` = 1200-1799 CE, `_18` = 1800-2399 CE, step 6).
The `_18` pair therefore covers the whole 1800-2200 target window with
margin to 2399. For reference, the full shipped oracle directory is
61 files / 54,432,304 bytes (28 sepl + 28 semo segments `_00`-`_162`,
plus 5 auxiliary files totalling 275,574 bytes); only the `_18` pair is
needed here. Auxiliary files (`sefstars.txt`, `fixstars.cat`,
`seleapsec.txt`, `ast_list.txt`, `seorbel.txt`) are not bundled; add
them (275,574 bytes) only if fixed-star features are exposed later.

Optional extension pairs, if pre-1800 or post-2399 dates must work
on-device/in-Space (same source directory, measured from the full
listing): `_12` pair (`sepl_12.se1` 483,757 + `semo_12.se1` 1,305,931 =
1,789,688 bytes, 1200-1799 CE) and `_24` pair (`sepl_24.se1` 484,373 +
`semo_24.se1` 1,308,123 = 1,792,496 bytes, 2400-2999 CE). Each added
600-year pair costs roughly another 1.79 MB.

## Placement and wiring

- Space repo layout: `ephe/sepl_18.se1` and `ephe/semo_18.se1` at the
  Space repo root under `ephe/`.
- Dockerfile copies `ephe/` to `/app/ephe` in the runtime image and the
  container env sets `EPHE_PATH=/app/ephe`. The Rust server builds its
  backend with `SwissEphemeris::with_ephe_path(mode, path)`
  (`crates/jyotish-ephem/src/lib.rs`, `with_ephe_path` at line 310;
  calls `swe_set_ephe_path` at line 659) whenever `EPHE_PATH` is set
  (`crates/jyotish-api/src/config.rs:40-50`).
- `EPHE_PATH` must be set explicitly in the Space environment. Without
  it the server looks for repo-relative `ephe/` / `../ephe` (then
  `DEFAULT_EPHE_DIR = "ephe"`), none of which exists in the runtime
  container working directory, and then falls through to the C library
  default -- i.e. the silent Moshier substitution path.

## Moshier warning

If the `.se1` files are missing or `EPHE_PATH` does not resolve, the C
library substitutes its built-in Moshier ephemeris (~arcsecond-class,
versus the `.se1` oracle). That is enough to flip discrete decisions
near cusps (nakshatra/pada of Moon or Lagna, dasha boundaries) that the
parity contract pins, so it must never happen silently in the Space:

- Ship the subset (above) -- do not rely on Moshier for dasha accuracy.
- Prefer the strict backend path (`planet_longitude_strict`,
  `crates/jyotish-ephem/src/lib.rs:411-428`) in hosted configuration so
  a missing-data deployment errors loudly instead of degrading.
- Smoke checklist in `README-HF.md` includes verifying the reported
  ephemeris source / a golden chart value, which catches this failure
  mode end-to-end.
- Dates outside 1800-2399 CE return whatever the subset cannot serve;
  document the range in the Space README and add extension pairs
  (above) if the use case grows.

## Git handling in the Space repo

Total subset size is 1,788,826 bytes. `semo_18.se1` alone is
1,304,771 bytes, which may cross Git LFS thresholds depending on the
Space repo's settings: enable LFS for `*.se1` in the Space repo if the
platform prompts for it, otherwise a plain commit of 1.71 MiB total is
fine. The `.dockerignore` excludes `ephe/*.txt`/`ephe/*.cat` helper
files but deliberately keeps the two `.se1` files in context.

## Licence note

`.se1` files redistribute only under the Swiss Ephemeris licence terms
(dual AGPL/commercial; this project uses the AGPL terms, see `NOTICE`
at the vedic-jyotish root). Owner to confirm data-file redistribution
terms before the Space (or any other bundled artifact) goes public.
This note is not legal advice.
