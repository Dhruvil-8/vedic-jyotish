"""Generate Longevity parity vectors from the PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space
  - app.service: setup_profile({"ayanamsa": "Lahiri", "node_type": "Mean"})
    under service.COMPUTE_LOCK; service._birth_context(birth) ->
    (dob, tob, place, jd_local, jd_ut, tz); service.chart_core(
    birth, PROFILE, varga_factors=()) -> (result, ctx, longs, by_name)
    with by_name longitudes and result["ascendant"]["degree"].
  - jhora.horoscope.prediction.longevity:
      life_span_range(jd, place) -> int code
        (0 = Alpayu, 1 = Madhyayu, 2 = Poornayu)
      _baladrishta_checks(jd, place) -> list[bool]
      _alpayu_checks(jd, place) -> list[bool]
      _madhyayu_checks(jd, place) -> list[bool]
    These functions may print diagnostics to stdout, so every call
    here is wrapped in contextlib.redirect_stdout(io.StringIO()).
  - jhora.panchanga.drik.hora_lagna(jd_local, place) -> raw return
    ([sign_idx, degree_in_sign]); recorded json-safe as-is.

All calls are made under service.COMPUTE_LOCK (an RLock).

Writes longevity_vectors.json next to this script with keys:
  generated_by, oracle, profile, samples
Each sample: label, birth, jd_local, jd_ut, lagna_deg,
  hora_lagna_raw, positions [{planet, sign_idx, sign_degree,
  longitude_deg} for the 9 grahas], life_span_code,
  checks {baladrishta: [bools], alpayu: [bools], madhyayu: [bools]}.
Floats are rounded to 6dp; tuples become lists.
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
try:
    from jhora.horoscope.prediction import longevity as lg
except ImportError as _e:
    sys.exit(f"oracle import failed (from jhora.horoscope.prediction import longevity as lg): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
try:
    from jhora.panchanga import drik
except ImportError as _e:
    sys.exit(f"oracle import failed (from jhora.panchanga import drik): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean"}

PLANETS = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]

# Per longevity.life_span_range docstring / service.longevity_block.
LIFE_SPAN_NAMES = {0: "Alpayu", 1: "Madhyayu", 2: "Poornayu"}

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
    ("London-1985", {
        "date": "21/03/1985", "time": "06:00:00",
        "lat": 51.5074, "lon": -0.1278, "timezone_offset_hours": 0,
        "city": "London",
    }),
]


def r6(x):
    return round(float(x), 6)


def json_safe(obj):
    """Recursively make obj JSON-safe: tuples -> lists, floats -> 6dp."""
    if obj is None or isinstance(obj, bool):
        return obj
    if isinstance(obj, int):
        return obj
    if isinstance(obj, float):
        return round(obj, 6)
    if isinstance(obj, str):
        return obj
    if isinstance(obj, dict):
        return {str(k): json_safe(v) for k, v in obj.items()}
    if isinstance(obj, (list, tuple)):
        return [json_safe(v) for v in obj]
    item = getattr(obj, "item", None)
    if callable(item):
        return json_safe(item())
    return str(obj)


def oracle_call(fn, *args, **kwargs):
    """Call an oracle function, swallowing its stdout diagnostics."""
    with contextlib.redirect_stdout(io.StringIO()):
        return fn(*args, **kwargs)


def main():
    samples = []
    with service.COMPUTE_LOCK:
        for label, birth in SAMPLES:
            oracle_call(service.setup_profile, dict(PROFILE))

            _dob, _tob, place, jd_local, jd_ut, _tz = oracle_call(
                service._birth_context, birth)

            result, _ctx, _longs, by_name = oracle_call(
                service.chart_core, birth, PROFILE, varga_factors=())

            # chart_core re-runs setup_profile internally; re-assert the
            # profile before the longevity / hora-lagna calls, which rely
            # on the same global PyJHora settings.
            oracle_call(service.setup_profile, dict(PROFILE))

            lagna_deg = r6(result["ascendant"]["degree"])
            assert 0.0 <= lagna_deg < 360.0, \
                f"{label}: lagna_deg={lagna_deg!r} out of [0, 360)"

            positions = []
            for planet in PLANETS:
                rec = by_name[planet]
                longitude_deg = r6(rec["full_degree"])
                positions.append({
                    "planet": planet,
                    "sign_idx": int(longitude_deg // 30) % 12,
                    "sign_degree": r6(rec["sign_degree"]),
                    "longitude_deg": longitude_deg,
                })
            assert len(positions) == 9, \
                f"{label}: expected 9 positions, got {len(positions)}"

            hora_lagna_raw = json_safe(
                oracle_call(drik.hora_lagna, jd_local, place))

            life_span_code = int(oracle_call(lg.life_span_range, jd_local, place))
            assert life_span_code in (0, 1, 2), \
                f"{label}: life_span_code={life_span_code!r} not in (0, 1, 2)"

            baladrishta = [bool(v) for v in oracle_call(
                lg._baladrishta_checks, jd_local, place)]
            alpayu = [bool(v) for v in oracle_call(
                lg._alpayu_checks, jd_local, place)]
            madhyayu = [bool(v) for v in oracle_call(
                lg._madhyayu_checks, jd_local, place)]

            samples.append({
                "label": label,
                "birth": dict(birth),
                "jd_local": r6(jd_local),
                "jd_ut": r6(jd_ut),
                "lagna_deg": lagna_deg,
                "hora_lagna_raw": hora_lagna_raw,
                "positions": positions,
                "life_span_code": life_span_code,
                "checks": {
                    "baladrishta": baladrishta,
                    "alpayu": alpayu,
                    "madhyayu": madhyayu,
                },
            })

    payload = {
        "generated_by": "gen_longevity_vectors.py",
        "oracle": (os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")) + "/jhora/horoscope/prediction/longevity.py "
                  r"(life_span_range/_baladrishta_checks/_alpayu_checks/"
                  r"_madhyayu_checks) + app.service (setup_profile/"
                  r"_birth_context/chart_core, Lahiri/Mean) + "
                  r"jhora.panchanga.drik.hora_lagna"),
        "profile": dict(PROFILE),
        "samples": samples,
    }

    out_path = Path(__file__).resolve().parent / "longevity_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path}")
    print(f"samples count: {len(samples)} (expected {len(SAMPLES)})")
    for s in samples:
        code = s["life_span_code"]
        checks = s["checks"]
        print(f"{s['label']}: life_span_code={code} "
              f"({LIFE_SPAN_NAMES.get(code)}) "
              f"jd_local={s['jd_local']} jd_ut={s['jd_ut']} "
              f"lagna_deg={s['lagna_deg']} "
              f"positions={len(s['positions'])} "
              f"baladrishta_len={len(checks['baladrishta'])} "
              f"alpayu_len={len(checks['alpayu'])} "
              f"madhyayu_len={len(checks['madhyayu'])} "
              f"hora_lagna_raw={json.dumps(s['hora_lagna_raw'])}")
    delhi = next(s for s in samples if s["label"] == "Delhi-1990")
    print(f"Delhi-1990 life_span_code: {delhi['life_span_code']} "
          f"({LIFE_SPAN_NAMES.get(delhi['life_span_code'])})")
    print(f"Delhi-1990 checks.baladrishta: "
          f"{json.dumps(delhi['checks']['baladrishta'])}")
    print(f"Delhi-1990 checks.alpayu: "
          f"{json.dumps(delhi['checks']['alpayu'])}")
    print(f"Delhi-1990 checks.madhyayu: "
          f"{json.dumps(delhi['checks']['madhyayu'])}")
    print(f"Delhi-1990 hora_lagna_raw: "
          f"{json.dumps(delhi['hora_lagna_raw'])}")


if __name__ == "__main__":
    main()
