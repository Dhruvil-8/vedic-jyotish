# Parity script environment

All `parity/check_*.py` and `parity/gen_*.py` scripts resolve their roots
from environment variables and portable repo-relative defaults:

| Variable | Default | Used for |
|---|---|---|
| `PYJHORA_RUST_DIR` | repo root (`parity/..`) | This repo (cargo workspace, vectors JSON) |
| `PYJHORA_DIR` | sibling `PyJHora-HF-Space` | Python oracle checkout (`sys.path` insert, `app.service` / `jhora` imports) |
| `EPHE_DIR` | `<PYJHORA_DIR>/jhora/data/ephe` (scripts that need the oracle); `ephe/` in this repo for standalone examples/checks | Swiss Ephemeris `.se1` files (Rust harnesses + oracle) |
| `JHORA_MCP_EXE` | `jhora-mcp` on `PATH` | Only `gen_gui_strengths.py` |

Requirements:

- Run with **Python 3.11** with **pyswisseph** installed — several checkers
  import `app.service` / `jhora.*` from the oracle checkout and compute
  through Swiss Ephemeris. Scripts that need the oracle fail with a clear
  message naming the missing import and these variables instead of a raw
  traceback.
- Rust harness examples are spawned via `cargo run` from
  `PYJHORA_RUST_DIR`; the ephemeris directory is passed through
  `EPHE_DIR`.

Example (explicit locations):

```bash
export PYJHORA_DIR=/path/to/PyJHora-HF-Space
export PYJHORA_RUST_DIR="$PWD"
export EPHE_DIR="$PYJHORA_DIR/jhora/data/ephe"
python3 parity/check_longevity.py
```
