"""Independent VERIFIER-2 parity check: jyotish-strengths vs strengths_vectors.json.

Spawns the harness (crates/jyotish-strengths/examples/parity_strengths.rs):
  cargo run -q --manifest-path crates/jyotish-strengths/Cargo.toml --example parity_strengths
(stdin: `S <jd_ut> <tz> <lat> <lon> <lagna_deg>`; jd_ut from
panchanga_vectors.json by matching label, lagna_deg from strengths_vectors;
stdout: SHAD/PANCHA/DWADSA/HARSHA/BHAVA/BHAVA_DRISHTI/ASPECT lines, END-terminated.)

Tolerances (gated):
  shadbala 6 components + total_shashtiamsa <= 0.05
  pancha <= 0.01
  dwadsa / harsha exact ints
  bhava_bala total_shashtiamsa <= 0.05
  bhava_drishti <= 0.02
  aspect Sun/Jupiter rows <= 0.05
Derived fields (total_rupas, strength_ratio_raw, bhava rupas/ratio_raw) and the
full 9x9 aspect matrix are reported as supplementary max-diffs.
Exit 0 iff no gated exceedance and no parse/comm errors.
"""
import os
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", str(Path(__file__).resolve().parent.parent)))
STRENGTHS = ROOT / "parity" / "strengths_vectors.json"
PANCHANGA = ROOT / "parity" / "panchanga_vectors.json"

SHAD_FIELDS = ["sthana_bala", "kaala_bala", "dig_bala", "cheshta_bala",
               "naisargika_bala", "drik_bala", "total_shashtiamsa",
               "total_rupas", "strength_ratio_raw"]
PLANETS7 = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn"]

TOL_SHAD = 0.05
TOL_PANCHA = 0.01
TOL_BHAVA = 0.05
TOL_DRISHTI = 0.02
TOL_ASPECT = 0.05

# Truth-side correction maps (PyJHora bugs corrected in the engine).
# Each sample maps per-planet shad field deltas and per-house bhava field
# deltas; expected = raw oracle vector + delta. Deltas include propagated
# downstream totals/bhava rows (vector values are rounded to 6 dp, engine
# components/totals to 2 dp, so the deltas are the exact differences at
# that precision).

# Declination-wrap correction (PyJHora drik.declination_of_planets
# compares sidereal+ayanamsa against [0, 180) before wrapping mod 360):
# Mumbai-2000 Mars = 349.578535 + Lahiri 22.729186 = 372.307721 deg.
# PyJHora flips its ayana-bala sign; the engine wraps correctly, so
# Mars kaala_bala (+13.54 shashtiamsas) and the downstream totals/bhava
# rows are expected to exceed the raw oracle vector by these deltas.
DECL_WRAP_CORRECTIONS = {
    "Mumbai-2000": {
        "shad": {
            "Mars": {
                "kaala_bala": 13.54,
                "total_shashtiamsa": 13.54,
                "total_rupas": 0.23,
                "strength_ratio_raw": 0.05,
            },
        },
        "bhava": {
            2: {"total_shashtiamsa": 13.54, "rupas": 0.23, "ratio_raw": 0.03},
            7: {"total_shashtiamsa": 13.54, "rupas": 0.23, "ratio_raw": 0.03},
        },
    },
}

# Classical shortest-arc wrap corrections (PyJHora strength.py):
# * `_dig_bala` method 1 computes round(abs(cusp - planet_long)/3, 2)
#   without wrapping 0..360, so values can exceed 60 shashtiamsas when
#   the planet/cusp straddle 0/360 (e.g. Sydney Moon 103.84, Mumbai
#   Mercury 95.89). The engine wraps to the shortest arc <= 180 deg so
#   dig_bala stays in [0, 60].
# * `_paksha_bala` computes round(abs(sun_long - moon_long)/3, 2)
#   without wrapping to <= 180 deg, so values can exceed 60 and malefics
#   can go negative (e.g. Sydney raw separation gives 74.42 instead of
#   the wrapped 45.58). The engine wraps the separation to <= 180 deg.
# Both changes propagate into total_shashtiamsa/rupas/ratio and bhava
# totals for the house owning the affected planet.
DIG_PAKSHA_WRAP_CORRECTIONS = {
    "Mumbai-2000": {
        "shad": {
            "Mercury": {
                "dig_bala": -71.78,
                "total_shashtiamsa": -71.78,
                "total_rupas": -1.2,
                "strength_ratio_raw": -0.17,
            },
            "Saturn": {
                "dig_bala": -8.12,
                "total_shashtiamsa": -8.12,
                "total_rupas": -0.14,
                "strength_ratio_raw": -0.02,
            },
        },
        "bhava": {
            4: {"total_shashtiamsa": -8.12, "rupas": -0.14, "ratio_raw": -0.02},
            5: {"total_shashtiamsa": -8.12, "rupas": -0.14, "ratio_raw": -0.02},
            9: {"total_shashtiamsa": -71.78, "rupas": -1.2, "ratio_raw": -0.17},
            12: {"total_shashtiamsa": -71.78, "rupas": -1.19, "ratio_raw": -0.17},
        },
    },
    "Sydney-2025": {
        "shad": {
            "Sun": {
                "kaala_bala": 28.84,
                "total_shashtiamsa": 28.84,
                "total_rupas": 0.48,
                "strength_ratio_raw": 0.1,
            },
            "Moon": {
                "kaala_bala": -57.68,
                "dig_bala": -87.68,
                "total_shashtiamsa": -145.36,
                "total_rupas": -2.43,
                "strength_ratio_raw": -0.4,
            },
            "Mars": {
                "kaala_bala": 28.84,
                "total_shashtiamsa": 28.84,
                "total_rupas": 0.48,
                "strength_ratio_raw": 0.1,
            },
            "Mercury": {
                "kaala_bala": 28.84,
                "total_shashtiamsa": 28.84,
                "total_rupas": 0.48,
                "strength_ratio_raw": 0.07,
            },
            "Jupiter": {
                "kaala_bala": -28.84,
                "total_shashtiamsa": -28.84,
                "total_rupas": -0.48,
                "strength_ratio_raw": -0.07,
            },
            "Venus": {
                "kaala_bala": -28.84,
                "total_shashtiamsa": -28.84,
                "total_rupas": -0.48,
                "strength_ratio_raw": -0.08,
            },
            "Saturn": {
                "kaala_bala": 28.84,
                "dig_bala": -63.08,
                "total_shashtiamsa": -34.24,
                "total_rupas": -0.57,
                "strength_ratio_raw": -0.11,
            },
        },
        "bhava": {
            1: {"total_shashtiamsa": -28.84, "rupas": -0.48, "ratio_raw": -0.07},
            2: {"total_shashtiamsa": 28.84, "rupas": 0.48, "ratio_raw": 0.07},
            3: {"total_shashtiamsa": -145.36, "rupas": -2.42, "ratio_raw": -0.35},
            4: {"total_shashtiamsa": 28.84, "rupas": 0.48, "ratio_raw": 0.07},
            5: {"total_shashtiamsa": 28.84, "rupas": 0.48, "ratio_raw": 0.07},
            6: {"total_shashtiamsa": -28.84, "rupas": -0.48, "ratio_raw": -0.07},
            7: {"total_shashtiamsa": 28.84, "rupas": 0.48, "ratio_raw": 0.07},
            8: {"total_shashtiamsa": -28.84, "rupas": -0.48, "ratio_raw": -0.07},
            9: {"total_shashtiamsa": -34.24, "rupas": -0.57, "ratio_raw": -0.08},
            10: {"total_shashtiamsa": -34.24, "rupas": -0.57, "ratio_raw": -0.08},
            11: {"total_shashtiamsa": -28.84, "rupas": -0.48, "ratio_raw": -0.07},
            12: {"total_shashtiamsa": 28.84, "rupas": 0.48, "ratio_raw": 0.07},
        },
    },
}

CORRECTION_TABLES = (DECL_WRAP_CORRECTIONS, DIG_PAKSHA_WRAP_CORRECTIONS)


def corrections_for(label):
    """Merge truth-side correction maps for one sample label."""
    merged = {"shad": {}, "bhava": {}}
    for table in CORRECTION_TABLES:
        entry = table.get(label, {})
        for planet, deltas in entry.get("shad", {}).items():
            merged["shad"].setdefault(planet, {}).update(deltas)
        for house, deltas in entry.get("bhava", {}).items():
            merged["bhava"].setdefault(int(house), {}).update(deltas)
    return merged


def fmt(x):
    return repr(float(x))


def main():
    with open(STRENGTHS, encoding="utf-8") as fh:
        samples = json.load(fh)["samples"]
    with open(PANCHANGA, encoding="utf-8") as fh:
        jd_by_label = {s["label"]: float(s["jd_ut"]) for s in json.load(fh)["samples"]}

    proc = subprocess.Popen(
        ["cargo", "run", "-q", "--manifest-path",
         str(ROOT / "crates" / "jyotish-strengths" / "Cargo.toml"),
         "--example", "parity_strengths"],
        cwd=str(ROOT), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        text=True, bufsize=1,
    )

    def query(q):
        """Return list of lines up to and including END (or to EOF)."""
        lines = []
        try:
            proc.stdin.write(q + "\n"); proc.stdin.flush()
            while True:
                ans = proc.stdout.readline()
                if not ans:
                    lines.append("EOF-NO-ANSWER"); break
                lines.append(ans.strip())
                if ans.strip() == "END":
                    break
        except (BrokenPipeError, OSError) as exc:
            lines.append(f"COMM-ERROR {exc}")
        return lines

    # maxima: key -> (maxdiff, where)
    maxima = {}
    exceed = []
    errors = []

    def upd(key, diff, where):
        cur = maxima.get(key)
        if cur is None or diff > cur[0]:
            maxima[key] = (diff, where)

    try:
        for s in samples:
            label = s["label"]
            if label not in jd_by_label:
                errors.append(f"{label}: no jd_ut in panchanga_vectors.json")
                continue
            jd_ut = jd_by_label[label]
            b = s["birth"]
            tz, lat, lon = (float(b["timezone_offset_hours"]), float(b["lat"]), float(b["lon"]))
            lagna = float(s["lagna_deg"])
            exp = s["strength"]
            lines = query(f"S {fmt(jd_ut)} {fmt(tz)} {fmt(lat)} {fmt(lon)} {fmt(lagna)}")
            got_shad, got_pancha, got_dwadsa, got_harsha = {}, {}, {}, {}
            got_bhava, got_drishti, got_aspect = {}, {}, {}
            for ln in lines:
                t = ln.split()
                if not t or t[0] in ("END",):
                    continue
                if t[0] == "ERR" or t[0].startswith(("COMM-", "EOF-")):
                    errors.append(f"{label}: harness {ln!r}")
                elif t[0] == "SHAD" and len(t) == 11:
                    got_shad[t[1]] = [float(x) for x in t[2:]]
                elif t[0] == "PANCHA" and len(t) == 3:
                    got_pancha[t[1]] = float(t[2])
                elif t[0] == "DWADSA" and len(t) == 3:
                    got_dwadsa[t[1]] = int(t[2])
                elif t[0] == "HARSHA" and len(t) == 3:
                    got_harsha[t[1]] = int(t[2])
                elif t[0] == "BHAVA" and len(t) == 5:
                    got_bhava[int(t[1])] = [float(x) for x in t[2:]]
                elif t[0] == "BHAVA_DRISHTI" and len(t) == 3:
                    got_drishti[int(t[1])] = float(t[2])
                elif t[0] == "ASPECT" and len(t) == 4:
                    got_aspect[(t[1], t[2])] = float(t[3])
                else:
                    errors.append(f"{label}: unparseable line {ln!r}")

            # --- shadbala ---
            corr = corrections_for(label)
            for p in PLANETS7:
                if p not in got_shad:
                    errors.append(f"{label} SHAD missing {p}"); continue
                shad_corr = corr["shad"].get(p, {})
                for i, f in enumerate(SHAD_FIELDS):
                    e = float(exp["shadbala"][p][f]) + float(shad_corr.get(f, 0.0))
                    g = got_shad[p][i]
                    d = abs(g - e)
                    upd(f"shad.{f}", d, f"{label} {p}")
                    if f in SHAD_FIELDS[:7] and d > TOL_SHAD:
                        exceed.append(f"SHAD {label} {p} {f}: got {g} exp {e} diff {d:.6f} > {TOL_SHAD}")
            # --- pancha / dwadsa / harsha ---
            for p in PLANETS7:
                if p in got_pancha:
                    e = float(exp["panchavargeeya_bala"][p]); d = abs(got_pancha[p] - e)
                    upd("pancha", d, f"{label} {p}")
                    if d > TOL_PANCHA:
                        exceed.append(f"PANCHA {label} {p}: got {got_pancha[p]} exp {e} diff {d:.6f} > {TOL_PANCHA}")
                else:
                    errors.append(f"{label} PANCHA missing {p}")
                if p in got_dwadsa:
                    e = int(exp["dwadasavargeeya_bala"][p])
                    upd("dwadsa_intdiff", abs(got_dwadsa[p] - e), f"{label} {p}")
                    if got_dwadsa[p] != e:
                        exceed.append(f"DWADSA {label} {p}: got {got_dwadsa[p]} exp {e}")
                else:
                    errors.append(f"{label} DWADSA missing {p}")
                if p in got_harsha:
                    e = int(exp["harsha_bala"][p])
                    upd("harsha_intdiff", abs(got_harsha[p] - e), f"{label} {p}")
                    if got_harsha[p] != e:
                        exceed.append(f"HARSHA {label} {p}: got {got_harsha[p]} exp {e}")
                else:
                    errors.append(f"{label} HARSHA missing {p}")
            # --- bhava ---
            for row in exp["bhava_bala"]:
                h = int(row["house"])
                if h not in got_bhava:
                    errors.append(f"{label} BHAVA missing house {h}"); continue
                for i, (f, tol) in enumerate([("total_shashtiamsa", TOL_BHAVA), ("rupas", None), ("ratio_raw", None)]):
                    e = float(row[f]) + float(corr["bhava"].get(h, {}).get(f, 0.0))
                    g = got_bhava[h][i]; d = abs(g - e)
                    upd(f"bhava.{f}", d, f"{label} H{h}")
                    if tol is not None and d > tol:
                        exceed.append(f"BHAVA {label} H{h} {f}: got {g} exp {e} diff {d:.6f} > {tol}")
            for row in exp["bhava_drishti_bala"]:
                h = int(row["house"])
                if h not in got_drishti:
                    errors.append(f"{label} BHAVA_DRISHTI missing house {h}"); continue
                e = float(row["value"]); g = got_drishti[h]; d = abs(g - e)
                upd("bhava_drishti", d, f"{label} H{h}")
                if d > TOL_DRISHTI:
                    exceed.append(f"BHAVA_DRISHTI {label} H{h}: got {g} exp {e} diff {d:.6f} > {TOL_DRISHTI}")
            # --- aspect: gated Sun/Jupiter rows; supplementary full matrix ---
            for rowp, cols in exp["aspect_relationship"].items():
                for colp, e0 in cols.items():
                    e = float(e0)
                    if (rowp, colp) not in got_aspect:
                        errors.append(f"{label} ASPECT missing {rowp}->{colp}"); continue
                    g = got_aspect[(rowp, colp)]; d = abs(g - e)
                    upd("aspect_full_suppl", d, f"{label} {rowp}->{colp}")
                    if rowp in ("Sun", "Jupiter"):
                        upd("aspect_sun_jup", d, f"{label} {rowp}->{colp}")
                        if d > TOL_ASPECT:
                            exceed.append(f"ASPECT {label} {rowp}->{colp}: got {g} exp {e} diff {d:.6f} > {TOL_ASPECT}")
            print(f"[{label}] jd_ut={jd_ut} tz={tz} lat={lat} lon={lon} lagna={lagna} "
                  f"shad={len(got_shad)} pancha={len(got_pancha)} bhava={len(got_bhava)} "
                  f"drishti={len(got_drishti)} aspect={len(got_aspect)}")
    finally:
        try:
            if proc.stdin and not proc.stdin.closed:
                proc.stdin.close()
        except OSError:
            pass
        try:
            rc = proc.wait(timeout=120)
        except subprocess.TimeoutExpired:
            proc.kill(); rc = proc.wait(timeout=10)

    print()
    print("=== Per-component max |diff| over 3 samples ===")
    order = [f"shad.{f}" for f in SHAD_FIELDS] + ["pancha", "dwadsa_intdiff", "harsha_intdiff",
             "bhava.total_shashtiamsa", "bhava.rupas", "bhava.ratio_raw",
             "bhava_drishti", "aspect_sun_jup", "aspect_full_suppl"]
    for k in order:
        if k in maxima:
            d, w = maxima[k]
            print(f"  {k:<28} max={d:.6f}  worst={w}")
    print(f"harness exit code: {rc}")
    print(f"errors ({len(errors)}):")
    for e in errors:
        print("  ERR:", e)
    print(f"exceedances ({len(exceed)}):")
    for e in exceed:
        print("  OVER:", e)
    passed = not errors and not exceed and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
