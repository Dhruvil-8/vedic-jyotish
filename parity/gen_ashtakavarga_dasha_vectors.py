"""Generate Ashtakavarga dasha parity vectors from the PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space
  - app.service.dasha_periods(birth, profile, "Ashtakavarga Dasha", depth=1)
    (pivoted periods; for Delhi/Mumbai/Sydney samples)
  - jhora.horoscope.dhasa.graha.ashtaka_varga.get_ashtaka_varga_dhasa_bhukthi
    (direct flat rows at depth 1 and 2 for Delhi, plus the shared
    carrier/weights/order builder output)

Writes ashtakavarga_dasha_vectors.json next to this script.
Completeness-audit artifact: the ashtakavarga *dasha* was missing from
graha_dasha_vectors.json (ashtakavarga_vectors.json covers the BAV/SAV
calculation itself, a different artifact).
"""
import contextlib
import io
import json
import os
import sys
from pathlib import Path

sys.path.insert(0, os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")))

import app.service as service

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
]


def json_safe(obj):
    if isinstance(obj, bool):
        return obj
    if isinstance(obj, float):
        return round(obj, 6)
    if isinstance(obj, int):
        return obj
    if isinstance(obj, str) or obj is None:
        return obj
    if isinstance(obj, (list, tuple)):
        return [json_safe(x) for x in obj]
    if isinstance(obj, dict):
        return {str(k): json_safe(v) for k, v in obj.items()}
    return str(obj)


def periods_to_records(periods):
    return [
        {
            "lord": p.get("lord"),
            "start": p.get("start"),
            "end": p.get("end"),
        }
        for p in periods
    ]


def main():
    samples = {}
    with service.COMPUTE_LOCK:
        for label, birth in SAMPLES:
            with contextlib.redirect_stdout(io.StringIO()):
                result = service.dasha_periods(
                    birth, PROFILE, "Ashtakavarga Dasha", depth=1
                )
            samples[label] = {
                "birth": dict(birth),
                "periods": periods_to_records(result["periods"]),
            }

        delhi_birth = next(b for lbl, b in SAMPLES if lbl == "Delhi-1990")
        dob, tob, place, _jdl, _jdu, _tz = service._birth_context(delhi_birth)
        from jhora.horoscope.dhasa.graha import ashtaka_varga as av

        direct = {}
        for depth in (1, 2):
            with contextlib.redirect_stdout(io.StringIO()):
                rows = av.get_ashtaka_varga_dhasa_bhukthi(
                    dob, tob, place, dhasa_level_index=depth
                )
            direct[f"depth{depth}"] = [
                {
                    "lords": [str(x) for x in r[0]],
                    "start": json_safe(list(r[1])),
                    "duration_years": json_safe(r[2]),
                }
                for r in rows
            ]

        with contextlib.redirect_stdout(io.StringIO()):
            _jd, _carriers, weights, order, planet_to_sign = (
                av._build_av_carriers_weights_order(dob, tob, place)
            )
        builder = {
            "weights": {str(k): v for k, v in weights.items()},
            "order": [int(c) for c in order],
            "planet_to_sign": {str(k): v for k, v in planet_to_sign.items()},
        }

    payload = {
        "generated_by": "gen_ashtakavarga_dasha_vectors.py",
        "oracle": "PyJHora ashtaka_varga via app.service.dasha_periods (Lahiri/Mean) + direct get_ashtaka_varga_dhasa_bhukthi (BAV_PLANET/MAX_STRENGTH/STRENGTH_ORDER defaults)",
        "profile": PROFILE,
        "samples": samples,
        "delhi_direct": direct,
        "delhi_builder": builder,
    }
    out_path = Path(__file__).resolve().parent / "ashtakavarga_dasha_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")
    print(f"wrote: {out_path}")
    for label, rec in samples.items():
        print(f"{label}: periods={len(rec['periods'])} first={rec['periods'][0] if rec['periods'] else None}")
    print(f"delhi_direct depth1={len(direct['depth1'])} depth2={len(direct['depth2'])}")
    print(f"builder weights={builder['weights']} order={builder['order']}")


if __name__ == "__main__":
    main()
