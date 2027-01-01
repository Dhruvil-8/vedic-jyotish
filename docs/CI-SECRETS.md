# Optional CI configuration: variables, secrets, and skip behavior

This document describes the **optional** GitHub Actions configuration for
`vedic-jyotish`. The required checks (`ci.yml` and the `lean-differential`
job in `.github/workflows/lean-verification.yml`) need **no repository
variables and no secrets**. They use only the repository contents and
public toolchains.

Optional jobs and features:

| Feature | Workflow / job | GitHub configuration | Required? | If unavailable |
|---|---|---|---|---|
| Lean core verification | `lean-verification.yml` / `lean-differential` | None | Yes | Fails normally |
| Aeneas refinement build | `lean-verification.yml` / `lean-aeneas` | Optional variable `AENEAS_BACKEND_DIR` | No | Skips with a warning/notice; no Aeneas result claimed |
| PyJHora oracle parity | `lean-verification.yml` / `oracle-parity` | Optional variables `PYJHORA_DIR` or `PYJHORA_REPO`, `PYJHORA_REF`, `PYJHORA_EPHE_DIR`; optional secret `PYJHORA_TOKEN` | No | Skips with a notice; no parity result claimed |
| Real-ephemeris Rust tests | `ci.yml` / `test`; local/manual runs | `JHORA_EPHE_DIR` environment (already set to bundled `ephe/`) | No secrets | Ephemeris-dependent tests are skipped or fail loudly depending on invocation |
| Provenance capture | `scripts/capture_provenance.py` in CI jobs | None | No | Records optional tools as unavailable |

GitHub configuration is under **Settings -> Secrets and variables ->
Actions**. Use **Variables** for non-secret paths/URLs and **Secrets** only
for credentials. Never put a token in a repository variable or URL.

## 1. Aeneas provisioning (`lean-aeneas` job)

The `lean-aeneas` job is optional and builds the Aeneas-generated refinement
project in `lean-aeneas/`. Its provisioning is pinned in
`.github/workflows/lean-verification.yml` (`env:`):

| Setting | Pinned value |
|---|---|
| `AENEAS_RELEASE_TAG` | `nightly-2026.12.29-f06cd91` |
| `AENEAS_RELEASE_URL` | `https://github.com/AeneasVerif/aeneas/releases/download/nightly-2026.12.29-f06cd91/aeneas-linux-x86_64.tar.gz` |
| `AENEAS_RELEASE_SHA256` | `03284ffecef9af04e1c1b2c253d02cf15fc344729e9892caf8ebb828af529ad8` |

No secret is required: the release asset is downloaded over HTTPS and
verified against the pinned SHA-256 before extraction. To change the
version, update all three values in a reviewed workflow change rather than
overriding them from a variable.

Optional pre-provisioned backend:

- **Repository variable `AENEAS_BACKEND_DIR`** (path): points to an existing
  Aeneas `backends/lean` directory on a runner that already has it (for
  example a self-hosted runner). If set and the directory exists, it is used
  instead of downloading the pinned release.
- If `AENEAS_BACKEND_DIR` is unset, empty, or absent on the runner, the job
  downloads and verifies the pinned release into `$RUNNER_TEMP/aeneas`.
- The directory must be compatible with `lean-aeneas/lakefile.lean` and the
  pinned Lean toolchain `leanprover/lean4:v4.38.0-rc2`.

Skip behavior when unavailable:

- If the download, SHA-256 check, extraction, or expected
  `backends/lean` directory check fails, provisioning writes a warning
  (`::warning title=Aeneas backend unavailable::...`) and sets
  `available=false`.
- All elan, Mathlib cache, and `lake build` steps are guarded by
  `if: steps.aeneas.outputs.available == 'true'`, so they are skipped.
- The job still emits a notice and step summary stating that the build was
  not run and **no Aeneas verification result is claimed**. Provenance is
  still captured and uploaded. The job does not fail merely because the
  optional Aeneas backend is unavailable.
- A real compile/proof failure when Aeneas *is* available fails the job
  normally.

## 2. Oracle parity (`oracle-parity` job)

The `oracle-parity` job in `.github/workflows/lean-verification.yml` runs
only on `pull_request` and `workflow_dispatch` (manual). It is optional and
runs the selected core parity harnesses against a PyJHora checkout plus
`pyswisseph`.

### Variables and secrets

Configure at most one checkout source:

| Name | Kind | Required? | Meaning |
|---|---|---|---|
| `PYJHORA_DIR` | Repository variable (path) or process environment | No | Path to an **existing** PyJHora checkout on the runner. This is primarily useful for self-hosted runners or a pre-provisioned workspace. Must contain `app/service.py` and `jhora/` (the PyJHora-HF-Space layout). |
| `PYJHORA_REPO` | Repository variable (git URL) | No | If `PYJHORA_DIR` is not an existing directory, the workflow fetches this repository shallowly into `$RUNNER_TEMP/pyjhora`. Needs network access to the URL. |
| `PYJHORA_REF` | Repository variable (string) | No | Branch, tag, or server-reachable commit to fetch when using `PYJHORA_REPO`. Defaults to the remote default branch (`HEAD`). |
| `PYJHORA_EPHE_DIR` | Repository variable (path) | No | Explicit Swiss Ephemeris `.se1` directory for the oracle run. If unset, the workflow uses `<PYJHORA_DIR>/jhora/data/ephe`, then the repository's `ephe/`. It must contain `sepl_18.se1` and `semo_18.se1`. |
| `PYJHORA_TOKEN` | Secret (string) | No | Read-only token for fetching a **private** `PYJHORA_REPO`. Passed only to the checkout-resolution step's git credential helper; never printed. Not needed for public repositories or pre-provisioned paths. |

Notes:

- On GitHub-hosted runners, `PYJHORA_DIR` only works if the directory is
  already present (for example via a runner image); otherwise configure
  `PYJHORA_REPO` (plus `PYJHORA_TOKEN` for private repositories).
- **Fork pull requests do not receive repository secrets** from the base
  repository. With a private `PYJHORA_REPO`, fork PRs skip cleanly; use
  manual `workflow_dispatch` or a same-repository PR, or provide a public
  checkout/path.
- Do not commit the PyJHora checkout, `.se1` data from a private source, or
  any token. The workflow has `permissions: contents: read`.

### Python / `pyswisseph` setup

When an oracle checkout is found, the job:

1. Uses `actions/setup-python@v5` with Python 3.11.
2. Installs the checkout's `requirements.txt` if present (a PyJHora-HF-Space
   checkout pins dependencies including `pyswisseph`).
3. Ensures the pinned `pyswisseph==2.10.3.2` is installed and verifies
   `import swisseph` (module version `2.10.03`).
4. Exports `PYJHORA_DIR`, `EPHE_DIR`, `EPHE_PATH`, and `JHORA_EPHE_DIR` for
   the parity scripts, and sets `PYJHORA_RUST_DIR` /
   `CARGO_TARGET_DIR` to the repository workspace.

No PyPI token or secret is required; packages come from public PyPI. If the
requirements install or the `swisseph` import fails, the job marks the
oracle dependencies unavailable, emits a warning, skips all parity scripts,
and claims **no parity result**.

### Selected core parity scripts

When the checkout, Swiss data, and Python environment are available, the
job runs these existing scripts (each is also runnable locally with the same
environment variables):

- `python3 parity/check_ephem.py` - `pyswisseph` vs Rust Swiss backend
- `python3 parity/check_chart.py` - arudhas, bhava spans, varnada vs oracle
- `python3 parity/check_chart_extra.py` - sphutas, doshas, argala
- `python3 parity/check_chart_remainder.py` - chart-remainder vectors
- `python3 parity/check_panchanga.py` - panchanga vectors
- `python3 parity/check_vectors.py` - varga and nakshatra vectors
- `python3 parity/check_ashtakavarga.py` - Ashtakavarga vectors + live oracle module
- `python3 parity/check_vimshottari.py` - Vimshottari vs live oracle + Swiss backend
- `python3 parity/check_graha_dashas.py` - graha dasha families tracking
- `python3 parity/check_rasi.py` - rasi dasha systems vs live oracle
- `python3 parity/check_tajaka.py` - Tajaka annual chart + sahams
- `python3 parity/check_yogas.py` - Ava-Saha + classical yogas
- `python3 parity/check_match.py` - exhaustive compatibility oracle dump
- `python3 parity/check_all_endpoints.py` with `HOSTED_BASE=http://127.0.0.1:17869` against a locally started `uvicorn app.main:app` from the configured PyJHora checkout — full 43-row REST + MCP endpoint matrix (24 pass, 10 documented divergences, 9 extension rows, 0 failures against the local PyJHora FastAPI layout)

Harnesses whose Rust example hard-codes a Windows-only ephemeris path
(`check_panchanga_ext.py`, `check_varnada_chakra.py`, `check_strengths.py`)
are intentionally not wired into this Linux job. `check_all_endpoints.py`
online mode depends on the hosted service and is not part of this
local-oracle job; its `--offline` mode is a Rust-only baseline check.

### Skip behavior when the oracle is unavailable

The `Resolve optional PyJHora oracle checkout` step checks for a configured,
usable checkout and Swiss data **before** installing dependencies or running
anything else. It skips with a clear notice and sets
`available=false` when:

- no `PYJHORA_DIR` or `PYJHORA_REPO` is configured;
- a configured `PYJHORA_DIR` path does not exist;
- a configured `PYJHORA_REPO` cannot be fetched;
- the checkout is missing `jhora/` or `app/service.py`; or
- no usable Swiss Ephemeris directory with `sepl_18.se1` and
  `semo_18.se1` is found.

The dependency step can additionally mark the environment unavailable if
installation/import fails. In every unavailable case:

- all parity script steps are skipped by their `if:` conditions;
- the job emits a notice/warning and a step summary with the reason;
- the summary explicitly says **no PyJHora/pyswisseph parity result is
  claimed**;
- the job completes without a false pass claim (it is a skip, not a parity
  result), and provenance is still captured with whatever configuration was
  available.

If the oracle *is* available and any selected parity script fails, the job
fails and the status summary says no successful parity result is claimed.

## 3. Real-ephemeris tests (`EPHE` directory)

The repository bundles the Swiss Ephemeris data in `ephe/` (61 files, about
52 MiB, including `sepl_18.se1` and `semo_18.se1`). No secret or LFS
credential is needed for that directory.

- `.github/workflows/ci.yml` sets
  `JHORA_EPHE_DIR: ${{ github.workspace }}/ephe` for the workspace test job,
  so the bundled data is available on Linux and Windows.
- The workspace job runs the ignored real-ephemeris Rust tests in
  `.github/workflows/ci.yml` using the bundled `ephe/` data:
  ```bash
  JHORA_EPHE_DIR="$PWD/ephe" cargo test --workspace --locked -- --ignored \
    --skip real_ephemeris_year_modes_match_live_python_oracle
  ```
  This covers 27 real-ephemeris tests. The skipped
  `real_ephemeris_year_modes_match_live_python_oracle` test is deliberately
  excluded from that step because it additionally requires a live PyJHora +
  pyswisseph environment; it runs separately in the optional `oracle-parity`
  job once that environment is available (with `PYTHON=python3`). Locally all
  28 tests pass when `PYTHON`, `PYJHORA_DIR`, and `JHORA_EPHE_DIR` point at the
  oracle environment.
- Set `JHORA_EPHE_DIR` explicitly when running them locally.
  Some crates also document `EPHE_DIR` / `JHORA_EPHE_DIR` for parity
  examples; the API service uses `EPHE_PATH` (the bundled Docker image sets
  `EPHE_PATH=/app/ephe`).
- A set-but-missing `JHORA_EPHE_DIR` fails loudly in the tests that support
  the resolver's strict mode; do not rely on a silent skip for a
  real-ephemeris gate. If `JHORA_EPHE_DIR` is unset and the historical
  development path is absent, tests may skip.
- To point a local/self-hosted run at different Swiss data, set
  `JHORA_EPHE_DIR` (Rust tests), `EPHE_DIR` / `EPHE_PATH` (parity examples
  and API), or `PYJHORA_EPHE_DIR` (optional oracle-parity workflow variable)
  to a complete `.se1` directory. Missing or wrong ephemeris data is not
  parity-grade and must not be represented as such.

## 4. Live API / MCP gate

`lean-verification.yml` (`lean-differential` job) also builds
`jyotish-api` and runs `python3 parity/check_live_api.py`, which starts the
real server locally with bundled `ephe/` and checks readiness, validation,
polar partial reports, three-profile concurrent isolation, HTTP + stdio MCP
(49 tools), and missing-`EPHE_PATH` 503 behavior. No repository variables or
secrets are needed.

## 5. Provenance capture

`scripts/capture_provenance.py` is stdlib-only and needs no secrets. Both
the `lean-differential`/`lean-aeneas` jobs and the `oracle-parity` job run
it and upload the JSON as a workflow artifact (`provenance-<run-id>-<job>`).

It records, where available:

- repository commit/branch/dirty state;
- Rust toolchain/rustc/cargo, `sweph-sys` / Swiss library metadata;
- Lean/elan toolchains, Lean project declarations, and Aeneas/Charon
  backend/version information;
- Python version, `pyswisseph` version/module path, PyJHora package or
  `PYJHORA_DIR` checkout commit/version;
- ephemeris directory and SHA-256 checksums of `.se1` files (bundled
  `ephe/` by default, or `--ephe-dir` / env overrides).

Environment variables it reads when present: `PYJHORA_DIR`, `EPHE_DIR`,
`JHORA_EPHE_DIR`, `PYJHORA_RUST_DIR`, and `AENEAS_BACKEND_DIR`. Missing
optional tools are recorded as unavailable rather than failing the run.
Generated provenance JSON is diagnostic evidence and should not be
committed. Use `python3 scripts/capture_provenance.py --output FILE` to write
a copy locally; `--root` and `--ephe-dir` override discovery.

## 6. Security checklist

- Keep `permissions: contents: read`; never grant write tokens to optional
  oracle/Aeneas jobs.
- Store only credentials in Actions **Secrets**; paths, refs, and repository
  URLs belong in Actions **Variables**.
- Never echo tokens: `PYJHORA_TOKEN` is scoped to the resolve step and used
  via a git credential helper.
- Pin external tools (Aeneas release + SHA-256, `pyswisseph==2.10.3.2`,
  Python 3.11) and review changes to pins.
- Optional jobs must skip honestly: a skipped job is not evidence of parity
  or Aeneas verification.
