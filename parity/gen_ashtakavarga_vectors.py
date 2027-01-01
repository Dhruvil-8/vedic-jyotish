"""Generate Ashtakavarga parity vectors from the PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space/app/service.py
  - setup_profile({"ayanamsa": "Lahiri", "node_type": "Mean"})
    under service.COMPUTE_LOCK.
  - chart_core(birth, profile) -> (result, ctx, longs, by_name);
    lagna_sign = result["ascendant"]["sign"].
  - _positions_list(ctx) -> PyJHora rasi_chart positions.
  - _ashtakavarga_block(positions, lagna_sign) ->
      {"bav": {planet: {sign: bindus}}, "sav": {sign: bindus},
       "sav_total": int,
       "sodhana_pindas": {planet: {"rasi_pinda", "graha_pinda",
                                   "sodhya_pinda"}},
       "sodhita_bav": {planet: {sign: bindus}}}
    (planets Sun..Saturn, signs Ar..Pi).
  - _house_list_strings(positions) -> 12 per-sign token strings; the
    Rust port consumes this same input representation, so it is
    recorded verbatim alongside the block.

Writes ashtakavarga_vectors.json next to this script with keys:
  generated_by, oracle, profile, samples
Each sample: label, birth, house_list, lagna_sign, ashtakavarga.
Sanity: sav_total == 337 for every sample (asserted).
"""
import os
import contextlib
import io
import json
import sys
from pathlib import Path

sys.path.insert(0, os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")))

try:
    import app.service as service
except ImportError as _e:
    sys.exit(f"oracle import failed (import app.service as service): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean"}

SAMPLES = [
    ("Delhi-1990", {
        "date": "01/01/1990", "time": "12:34:00",
        "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5,
        "city": "Delhi",
    }),
    ("Mumbai-2000", {
        "date": "29/02/2000", "time": "23:59:00",
        "lat": 19.076, "lon": 72.8777, "timezone_offset_hours": 5.5,
        "city": "Mumbai",
    }),
    ("Sydney-2025", {
        "date": "31/12/2025", "time": "18:45:00",
        "lat": -33.8688, "lon": 151.2093, "timezone_offset_hours": 11,
        "city": "Sydney",
    }),
    ("Tokyo-1980", {
        "date": "15/11/1980", "time": "08:20:00",
        "lat": 35.6762, "lon": 139.6503, "timezone_offset_hours": 9,
        "city": "Tokyo",
    }),
]


def oracle_call(fn, *args):
    """Call an oracle function, swallowing its stdout diagnostics."""
    with contextlib.redirect_stdout(io.StringIO()):
        return fn(*args)


def main():
    samples = []
    with service.COMPUTE_LOCK:
        for label, birth in SAMPLES:
            service.setup_profile(PROFILE)
            result, ctx, _longs, _by_name = oracle_call(service.chart_core, birth, PROFILE)
            lagna_sign = result["ascendant"]["sign"]
            positions = oracle_call(service._positions_list, ctx)
            house_list = oracle_call(service._house_list_strings, positions)
            block = oracle_call(service._ashtakavarga_block, positions, lagna_sign)

            if "error" in block:
                raise RuntimeError(f"{label}: ashtakavarga block error: {block['error']}")
            sav_total = block.get("sav_total")
            assert sav_total == 337, f"{label}: sav_total={sav_total!r}, expected 337"

            samples.append({
                "label": label,
                "birth": dict(birth),
                "house_list": list(house_list),
                "lagna_sign": lagna_sign,
                "ashtakavarga": block,
            })

    payload = {
        "generated_by": "gen_ashtakavarga_vectors.py",
        "oracle": (os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")) + "/app/service.py "
                  "(_ashtakavarga_block via chart_core/_positions_list, Lahiri/Mean)"),
        "profile": dict(PROFILE),
        "samples": samples,
    }

    out_path = Path(__file__).resolve().parent / "ashtakavarga_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path}")
    print(f"samples count: {len(samples)} (expected {len(SAMPLES)})")
    for s in samples:
        print(f"{s['label']}: lagna_sign={s['lagna_sign']} "
              f"sav_total={s['ashtakavarga'].get('sav_total')} "
              f"house_list={json.dumps(s['house_list'])}")
    delhi = next(s for s in samples if s["label"] == "Delhi-1990")
    print(f"Delhi-1990 sodhana_pindas Sun: "
          f"{json.dumps(delhi['ashtakavarga'].get('sodhana_pindas', {}).get('Sun'))}")
    print(f"Delhi-1990 sodhita_bav Sun: "
          f"{json.dumps(delhi['ashtakavarga'].get('sodhita_bav', {}).get('Sun'))}")


if __name__ == "__main__":
    main()
