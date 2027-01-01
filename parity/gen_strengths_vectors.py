"""Generate Strengths (Shadbala/Bhava Bala) parity vectors from the
PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space/app/service.py
  - strength_block(birth, profile) -> dict with (under the given profile):
      "shadbala": per-planet (Sun..Saturn) dicts labelled
          sthana_bala, kaala_bala, dig_bala, cheshta_bala,
          naisargika_bala, drik_bala, total_shashtiamsa, total_rupas,
          strength_ratio_raw
      "bhava_bala": 12 per-house dicts {house, total_shashtiamsa,
          rupas, ratio_raw} (or "bhava_bala_raw" if shape differs)
      "vimshopaka_shadvarga" / "vimshopaka_saptavarga" /
          "vimshopaka_dasavarga": per-planet {amsa_name, group, score}
      "panchavargeeya_bala", "dwadasavargeeya_bala", "harsha_bala":
          per-planet values
      "bhava_drishti_bala": per-house {house, value}
      "aspect_relationship": per-planet row of per-planet values
      plus any "<section>_error" fields when a section fails.
    The whole block is recorded as-is (including vimshopaka_* keys
    and any *_error fields). strength_block acquires COMPUTE_LOCK
    internally; calls here are additionally wrapped in it.
  - chart_core(birth, profile) -> (result, ctx, longs, by_name);
    caller must hold COMPUTE_LOCK. lagna_deg is taken from
    result["ascendant"]["degree"] (full 0-360 longitude of the
    ascendant), recorded explicitly because the Rust port needs
    lagna as an input.

Writes strengths_vectors.json next to this script with keys:
  generated_by, oracle, profile, samples
Each sample: label, birth, lagna_deg, strength (json-safe block:
tuples -> lists, floats rounded to 6 dp).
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

PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean",
           "house_system": "WholeSign",
           "dasha_year": "Sidereal365.256363004"}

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
]


def json_safe(obj):
    """Recursively make obj JSON-safe: tuples -> lists, floats -> 6dp."""
    if obj is None or isinstance(obj, (bool, str, int)):
        return obj
    if isinstance(obj, float):
        return round(obj, 6)
    if isinstance(obj, dict):
        return {str(k): json_safe(v) for k, v in obj.items()}
    if isinstance(obj, (list, tuple)):
        return [json_safe(v) for v in obj]
    item = getattr(obj, "item", None)
    if callable(item):
        return json_safe(item())
    return str(obj)


def oracle_call(fn, *args):
    """Call an oracle function, swallowing its stdout diagnostics."""
    with contextlib.redirect_stdout(io.StringIO()):
        return fn(*args)


def main():
    samples = []
    with service.COMPUTE_LOCK:
        for label, birth in SAMPLES:
            block = oracle_call(service.strength_block, birth, PROFILE)
            result, _ctx, _longs, _by_name = oracle_call(
                service.chart_core, birth, PROFILE)
            lagna_deg = round(float(result["ascendant"]["degree"]), 6)
            assert 0.0 <= lagna_deg < 360.0, \
                f"{label}: lagna_deg={lagna_deg!r} out of [0, 360)"

            strength = json_safe(block)
            assert "shadbala" in strength and len(strength["shadbala"]) == 7, \
                f"{label}: missing/invalid shadbala section: " \
                f"{sorted(strength) if isinstance(strength, dict) else type(strength)}"

            samples.append({
                "label": label,
                "birth": dict(birth),
                "lagna_deg": lagna_deg,
                "strength": strength,
            })

    payload = {
        "generated_by": "gen_strengths_vectors.py",
        "oracle": (os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")) + "/app/service.py "
                  "(strength_block; chart_core for lagna_deg, "
                  "Lahiri/Mean/WholeSign/Sidereal365.256363004)"),
        "profile": dict(PROFILE),
        "samples": samples,
    }

    out_path = Path(__file__).resolve().parent / "strengths_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path}")
    print(f"samples count: {len(samples)} (expected {len(SAMPLES)})")
    for s in samples:
        errs = [k for k in s["strength"] if k.endswith("_error")]
        print(f"{s['label']}: lagna_deg={s['lagna_deg']} "
              f"shadbala_planets={len(s['strength'].get('shadbala', {}))} "
              f"bhava_bala_houses={len(s['strength'].get('bhava_bala', []))} "
              f"strength_keys={sorted(s['strength'])} errors={errs}")
    delhi = next(s for s in samples if s["label"] == "Delhi-1990")
    print(f"Delhi-1990 shadbala Sun: "
          f"{json.dumps(delhi['strength'].get('shadbala', {}).get('Sun'))}")


if __name__ == "__main__":
    main()
