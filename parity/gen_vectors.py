"""Generate parity test vectors from the PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space/app/serializers.py
  - SIGN_CODES: list of 12 two-letter sign codes, index 0="Ar" .. 11="Pi"
  - NAKSHATRAS: list of 27 nakshatra names
  - nakshatra_pada(longitude: float) -> (nakshatra_name: str, pada: int)
  - varga_sign(longitude: float, factor: int) -> (sign_code: str, degree_in_part: float)
  - house_from(sign_code_str: str, lagna_sign: str) -> int  (not used here)

Writes vectors.json next to this script with keys:
  generated_by, oracle, varga, nakshatra
Floats are rounded to 6 decimals in the JSON output.
"""
import os
import json
import sys
from pathlib import Path

sys.path.insert(0, os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")))

try:
    from app.serializers import NAKSHATRAS, SIGN_CODES, nakshatra_pada, varga_sign
except ImportError as _e:
    sys.exit(f"oracle import failed (from app.serializers import NAKSHATRAS, SIGN_CODES, nakshatra_pada, varga_sign): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

LONGITUDES = [0.0, 0.001, 13.3333, 29.9999, 30.0, 59.9999, 90.0, 180.0, 256.889783, 306.782481, 355.888558, 359.9999]
FACTORS = [2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 16, 20, 24, 27, 30, 40, 45, 60]

ORACLE_PATH = os.path.join(os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")), "app", "serializers.py")


def r6(x):
    return round(float(x), 6)


def main():
    varga = []
    for lon in LONGITUDES:
        for f in FACTORS:
            sign, degree_in_part = varga_sign(lon, f)
            varga.append({
                "longitude": r6(lon),
                "factor": f,
                "sign": sign,
                "sign_index": SIGN_CODES.index(sign),
                "degree_in_part": r6(degree_in_part),
            })

    nakshatra = []
    for lon in LONGITUDES:
        name, pada = nakshatra_pada(lon)
        milli_lon = int(lon * 1000)
        nakshatra.append({
            "longitude": r6(lon),
            "nakshatra_index": NAKSHATRAS.index(name),
            "nakshatra": name,
            "pada": int(pada),
            "sign_index": int(lon // 30),
            "milli": {
                "nak_idx_milli": (milli_lon * 27) // 360000,
                "pada_idx_milli": (milli_lon * 108) // 360000,
                "pada_num": ((milli_lon * 108) // 360000) % 4 + 1,
            },
        })

    payload = {
        "generated_by": str(Path(__file__).resolve()),
        "oracle": ORACLE_PATH,
        "varga": varga,
        "nakshatra": nakshatra,
    }

    out_path = Path(__file__).resolve().parent / "vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    # Sanity prints
    print(f"wrote: {out_path}")
    print(f"varga count: {len(varga)} (expected {len(LONGITUDES) * len(FACTORS)})")
    print(f"nakshatra count: {len(nakshatra)} (expected {len(LONGITUDES)})")

    def nak_entry(lon):
        return next(e for e in nakshatra if e["longitude"] == r6(lon))

    def varga_entry(lon, factor):
        return next(e for e in varga if e["longitude"] == r6(lon) and e["factor"] == factor)

    print(f"lon 306.782481 nakshatra: {nak_entry(306.782481)} (expect Shatabhisha pada 1)")
    print(f"lon 355.888558 nakshatra: {nak_entry(355.888558)} (expect Revati pada 3)")
    print(f"D9 (factor 9) of 355.888558: {varga_entry(355.888558, 9)} (expect Aq index 10)")
    print(f"D10 (factor 10) of 355.888558: {varga_entry(355.888558, 10)} (expect Cn index 3)")


if __name__ == "__main__":
    main()
