# Parity script environment

All `parity/check_*.py` and `parity/gen_*.py` scripts resolve their roots
from environment variables, defaulting to the original checkout locations
on this machine (`D:\Astrology\PyJHora-HF-Space`, `D:\Astrology\pyjhora-rust`):

| Variable | Default | Used for |
|---|---|---|
| `PYJHORA_RUST_DIR` | `D:\Astrology\pyjhora-rust` | This repo (cargo workspace, vectors JSON) |
| `PYJHORA_DIR` | `D:\Astrology\PyJHora-HF-Space` | Python oracle checkout (`sys.path` insert, `app.service` / `jhora` imports) |
| `EPHE_DIR` | `<PYJHORA_DIR>\jhora\data\ephe` | Swiss Ephemeris `.se1` files (Rust harnesses + oracle) |
| `JHORA_MCP_EXE` | `D:\Astrology\jhora-mcp-rust\target\release\jhora-mcp.exe` | Only `gen_gui_strengths.py` |

Requirements:

- Run with **Python 3.11** (`py -3.11` on Windows) with **pyswisseph**
  installed — several checkers import `app.service` / `jhora.*` from the
  oracle checkout and compute through Swiss Ephemeris. Scripts that need
  the oracle fail with a clear message naming the missing import and
  these variables instead of a raw traceback.
- Rust harness examples are spawned via `cargo run` from
  `PYJHORA_RUST_DIR`; the ephemeris directory is passed through
  `EPHE_DIR`.

Example (explicit locations):

```powershell
$env:PYJHORA_DIR = "D:\Astrology\PyJHora-HF-Space"
$env:PYJHORA_RUST_DIR = "D:\Astrology\pyjhora-rust"
$env:EPHE_DIR = "$env:PYJHORA_DIR\jhora\data\ephe"
py -3.11 parity\check_longevity.py
```
