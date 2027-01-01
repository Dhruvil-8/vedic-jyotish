"""Generate annual dasha parity vectors from the PyJHora Python oracle.

Oracle (read-only): PyJHora-HF-Space
  - app.service.annual_dasha(birth, profile, system, years_completed)
    (app/service.py:1541; task brief said ~1251, file has since grown)
    returns {"system", "years_completed", "depth": 2, "periods", "note"}
    where periods are pivoted nested dicts {lord, start, end?,
    antardashas?, ...} built by _pivot_periods (service.py:416).
    The pivoted oracle omits "end" on the last sibling node, so end
    is read with .get() and records null there.
    System keys are normalized inside the oracle (_norm_system), so
    "varsha_narayana" -> "varshanarayana" and
    "varsha_vimsottari" -> "varshavimsottari".
  - app.service.sudarsana_dasha(birth, profile) (app/service.py:1593)
    returns {"system": "Sudarsana", "engine_raw": ..., "note": ...}.
  - Each call acquires service.COMPUTE_LOCK (an RLock) internally;
    this script also holds COMPUTE_LOCK around all of its calls.

Writes annual_vectors.json next to this script with keys:
  generated_by, oracle, profile,
  samples: [{label, birth, years_completed,
             systems: {<sys>: {periods_flat, raw_periods,
                               raw_periods_truncated, ...} or
                              {error, periods_flat, raw_periods}},
             sudarsana_raw}]

years_completed per sample (recorded per sample in the output):
  Delhi-1990: 33, Mumbai-2000: 10, Sydney-2025: 0

periods_flat ordering: all top-level (MD) rows in oracle order,
followed by the first MD's children rows (antardashas, plus their
pratyantardashas if ever present) in oracle order. Every row carries
md_lord (its own lord for MD rows; the parent MD lord for child
rows), so either grouping can be reconstructed from lords_path
length (1 = MD row, 2 = antardasha row, 3 = pratyantardasha row).

raw_periods: the full json-safe result["periods"] when its compact
JSON encoding is < 200 KiB; otherwise only the top 2 MDs, with
raw_periods_truncated=true and raw_periods_note recording the full
size. sudarsana_raw: the full json-safe Sudarsana result when
< 200 KiB; otherwise {_truncated, total_size_bytes, keys,
first_level_summary, note}.

Floats are rounded to 6 decimals in the JSON output (json_safe
helper: tuples->lists, floats rounded 6dp).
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

SYSTEMS = ["mudda", "patyayini", "varsha_narayana", "varsha_vimsottari"]

SAMPLES = [
    ("Delhi-1990", {
        "date": "01/01/1990", "time": "12:34:00",
        "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5,
        "city": "Delhi",
    }, 33),
    ("Mumbai-2000", {
        "date": "29/02/2000", "time": "23:59:00",
        "lat": 19.076, "lon": 72.8777, "timezone_offset_hours": 5.5,
        "city": "Mumbai",
    }, 10),
    ("Sydney-2025", {
        "date": "31/12/2025", "time": "18:45:00",
        "lat": -33.8688, "lon": 151.2093, "timezone_offset_hours": 11,
        "city": "Sydney",
    }, 0),
]

SIZE_LIMIT = 200 * 1024  # 200 KiB
CHILD_KEYS = ("antardashas", "pratyantardashas")


def json_safe(obj):
    """Recursively convert a value to JSON-safe data.

    Tuples/lists become lists, floats are rounded to 6dp, strings are
    kept as-is, ints/bools/None are preserved, anything else is str().
    """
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


def _row(lords_path, node, md_lord):
    lord = json_safe(node.get("lord")) if isinstance(node, dict) else None
    return {
        "lords_path": list(lords_path),
        "lord": lord,
        "start": json_safe(node.get("start")) if isinstance(node, dict) else None,
        "end": json_safe(node.get("end")) if isinstance(node, dict) else None,
        "md_lord": json_safe(md_lord),
    }


def flatten_periods(periods):
    """Pivoted oracle periods -> flat rows.

    All top-level MD rows in oracle order, then the first MD's
    children rows (antardashas if present; their pratyantardashas
    too, if ever present) with md_lord attached.
    """
    periods = periods or []
    rows = []
    for md in periods:
        lord = md.get("lord") if isinstance(md, dict) else None
        rows.append(_row([json_safe(lord)], md, lord))
    if periods and isinstance(periods[0], dict):
        first_md = periods[0]
        md_lord = first_md.get("lord")

        def visit(node, parent_path):
            path = parent_path + [json_safe(node.get("lord"))]
            rows.append(_row(path, node, md_lord))
            for key in CHILD_KEYS:
                for child in node.get(key, []) or []:
                    if isinstance(child, dict):
                        visit(child, path)

        for key in CHILD_KEYS[:1]:  # antardashas of the first MD
            for ad in first_md.get(key, []) or []:
                if isinstance(ad, dict):
                    visit(ad, [json_safe(md_lord)])
        if not first_md.get("antardashas"):
            # Fallback: any other list-of-period-dicts child key.
            for key, val in first_md.items():
                if key in CHILD_KEYS or not isinstance(val, list):
                    continue
                if val and all(isinstance(x, dict) and "lord" in x for x in val):
                    for child in val:
                        visit(child, [json_safe(md_lord)])
    return rows


def size_bytes(obj):
    return len(json.dumps(obj).encode("utf-8"))


def shallow_summary(value):
    """One-level structure summary of a json-safe value."""
    if isinstance(value, dict):
        return {"type": "dict", "len": len(value),
                "keys": [str(k) for k in list(value.keys())[:20]]}
    if isinstance(value, list):
        first = value[0] if value else None
        return {"type": "list", "len": len(value),
                "first_item_type": type(first).__name__ if value else None,
                "first_item_keys": ([str(k) for k in list(first.keys())[:20]]
                                    if isinstance(first, dict) else None)}
    if isinstance(value, str):
        return {"type": "str", "len": len(value)}
    return {"type": type(value).__name__, "value": json_safe(value)}


def truncate_result(safe, total_size):
    """Keys + first-level structure summary for an oversized result."""
    if isinstance(safe, dict):
        return {
            "_truncated": True,
            "total_size_bytes": total_size,
            "keys": [str(k) for k in safe.keys()],
            "first_level_summary": {str(k): shallow_summary(v)
                                     for k, v in safe.items()},
            "note": (f"full json-safe result exceeded 200 KiB "
                     f"({total_size} bytes); truncated to keys + "
                     f"first-level structure summary"),
        }
    return {
        "_truncated": True,
        "total_size_bytes": total_size,
        "summary": shallow_summary(safe),
        "note": (f"full json-safe result exceeded 200 KiB "
                 f"({total_size} bytes); truncated to structure summary"),
    }


def call_annual(birth, system, years_completed):
    """Call the oracle annual_dasha, swallowing any stdout it prints."""
    with contextlib.redirect_stdout(io.StringIO()):
        return service.annual_dasha(birth, PROFILE, system, years_completed)


def call_sudarsana(birth):
    """Call the oracle sudarsana_dasha, swallowing printed stdout."""
    with contextlib.redirect_stdout(io.StringIO()):
        return service.sudarsana_dasha(birth, PROFILE)


def system_entry(birth, system, years_completed):
    result = call_annual(birth, system, years_completed)
    periods = result.get("periods") if isinstance(result, dict) else None
    safe_periods = json_safe(periods or [])
    raw_size = size_bytes(safe_periods)
    truncated = raw_size >= SIZE_LIMIT
    entry = {
        "periods_flat": flatten_periods(periods),
        "raw_periods": safe_periods[:2] if truncated else safe_periods,
        "raw_periods_truncated": truncated,
    }
    if truncated:
        entry["raw_periods_note"] = (
            f"full raw_periods exceeded 200 KiB ({raw_size} bytes); "
            f"kept top 2 MDs only")
    debug = {
        "md_count": len(periods or []),
        "raw_size_bytes": raw_size,
        "result_system": json_safe(result.get("system"))
        if isinstance(result, dict) else None,
        "result_years_completed": json_safe(result.get("years_completed"))
        if isinstance(result, dict) else None,
    }
    return entry, debug


def sudarsana_entry(birth):
    result = call_sudarsana(birth)
    safe = json_safe({} if result is None else result)
    total = size_bytes(safe)
    if total >= SIZE_LIMIT:
        return truncate_result(safe, total), total, True
    return safe, total, False


def main():
    samples_out = []
    errors = []
    report = []  # (label, system, entry dict, debug dict)
    sud_debug = {}

    with service.COMPUTE_LOCK:
        for label, birth, years_completed in SAMPLES:
            systems_out = {}
            for system in SYSTEMS:
                debug = {}
                try:
                    entry, debug = system_entry(birth, system,
                                                years_completed)
                except Exception as e:  # record, don't crash
                    msg = f"{type(e).__name__}: {e}"
                    errors.append(f"{label}/{system}: {msg}")
                    entry = {"error": msg, "periods_flat": [],
                             "raw_periods": [], "raw_periods_truncated": False}
                systems_out[system] = entry
                report.append((label, system, entry, debug))

            try:
                sudarsana_raw, sud_size, sud_trunc = sudarsana_entry(birth)
            except Exception as e:  # record, don't crash
                msg = f"{type(e).__name__}: {e}"
                errors.append(f"{label}/sudarsana: {msg}")
                sudarsana_raw, sud_size, sud_trunc = {"error": msg}, None, False
            sud_debug[label] = {"size_bytes": sud_size, "truncated": sud_trunc}

            samples_out.append({
                "label": label,
                "birth": dict(birth),
                "years_completed": years_completed,
                "systems": systems_out,
                "sudarsana_raw": sudarsana_raw,
            })

    payload = {
        "generated_by": "gen_annual_vectors.py",
        "oracle": ("PyJHora app.service.annual_dasha "
                   "(app/service.py:1541) + app.service.sudarsana_dasha "
                   "(app/service.py:1593); Lahiri/Mean/WholeSign/"
                   "Sidereal365.256363004"),
        "profile": dict(PROFILE),
        "samples": samples_out,
    }

    out_path = Path(__file__).resolve().parent / "annual_vectors.json"
    with open(out_path, "w", encoding="utf-8") as fh:
        json.dump(payload, fh, indent=2)
        fh.write("\n")

    print(f"wrote: {out_path} ({size_bytes(payload)} bytes)")
    print(f"samples: {len(SAMPLES)} systems: {SYSTEMS}")
    for label, system, entry, dbg in report:
        if "error" in entry:
            print(f"{label} years_completed="
                  f"{next(y for l, _, y in SAMPLES if l == label)} "
                  f"{system}: ERROR {entry['error']}")
        else:
            mds = sum(1 for r in entry["periods_flat"]
                      if len(r["lords_path"]) == 1)
            ads = sum(1 for r in entry["periods_flat"]
                      if len(r["lords_path"]) == 2)
            print(f"{label} {system}: MDs={dbg.get('md_count')} "
                  f"flat={len(entry['periods_flat'])} (md_rows={mds} "
                  f"ad_rows={ads}) raw={dbg.get('raw_size_bytes')}B "
                  f"truncated={entry['raw_periods_truncated']}")
    for s in samples_out:
        dbg = sud_debug.get(s["label"], {})
        raw = s["sudarsana_raw"]
        if isinstance(raw, dict) and "error" in raw:
            print(f"{s['label']} sudarsana: ERROR {raw['error']}")
        else:
            keys = (list(raw.keys()) if isinstance(raw, dict)
                    else type(raw).__name__)
            print(f"{s['label']} sudarsana: size={dbg.get('size_bytes')}B "
                  f"truncated={dbg.get('truncated')} keys={keys}")
            if isinstance(raw, dict) and not raw.get("_truncated"):
                for k, v in raw.items():
                    summary_str = json.dumps(shallow_summary(v))[:400]
                    print(f"    {k}: {summary_str}")
    print("Delhi-1990 first rows:")
    for system in ("mudda", "varsha_narayana"):
        entry = next(e for lbl, sysname, e, _dbg in report
                     if lbl == "Delhi-1990" and sysname == system)
        if "error" in entry:
            print(f"  {system}: ERROR {entry['error']}")
        else:
            for row in entry["periods_flat"][:3]:
                print(f"  {system}: {json.dumps(row)}")
    print(f"errors total: {len(errors)}")
    for err in errors:
        print(f"  ERROR {err}")


if __name__ == "__main__":
    main()
