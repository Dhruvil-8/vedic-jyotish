"""Independent Module-4b parity check: jyotish-core graha dasha families
(24 systems) vs graha_dasha_vectors.json (PyJHora oracle, depth=1; plus
Yogini/Ashtottari Delhi depth=2 spot).

Spawns `cargo run -q -p jyotish-core --example parity_graha` (real Swiss
backend, Lahiri):
  G <jd_ut> <tz> <lagna_deg> <system...>   depth=1
  D <jd_ut> <tz> <lagna_deg> <system...>   depth=2
    -> BAL / MD... / AD... / END
System keys are the vectors' display names fed verbatim (dispatcher
normalisation is case/space-insensitive). jd_ut/tz come from
panchanga_vectors.json; lagna_deg per sample is computed live from the
Python oracle (service.chart_core ascendant degree, Lahiri profile,
under COMPUTE_LOCK) since the vectors do not store it.

Lord comparison: Karaka oracle strings "('atma_karaka', 6)" are mapped to
the Rust clean form "atma_karaka:Saturn" via PLANETS[6] (planet part
compared; raw format difference noted separately). Saptharishi numeric
strings and all other lords compare exact.

PASS criteria: lord sequences exact for all systems×samples; MD start
diffs <= 24 h for all systems EXCEPT Kaala (quantified separately);
last-end null on both sides; depth-2 spots match (MD sequence, flattened
AD sequence, first-AD start/end within 24 h).
"""
import contextlib
import io
import json
import os
import re
import subprocess
import sys
from datetime import datetime
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
EPHE_DIR = os.environ.get("EPHE_DIR", os.path.join(os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")), "jhora", "data", "ephe"))
GRAHA_VECTORS = ROOT / "parity" / "graha_dasha_vectors.json"
PAN_VECTORS = ROOT / "parity" / "panchanga_vectors.json"
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean",
           "house_system": "WholeSign",
           "dasha_year": "Sidereal365.256363004"}
PLANETS = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]
MAX_START_H = 24.0

# Birth inputs, verbatim from parity/gen_graha_dasha_vectors.py SAMPLES.
BIRTHS = {
    "Delhi-1990": {"date": "01/01/1990", "time": "12:34:00", "lat": 28.6139,
                   "lon": 77.209, "timezone_offset_hours": 5.5, "city": "Delhi"},
    "Mumbai-2000": {"date": "29/02/2000", "time": "23:59:00", "lat": 19.076,
                    "lon": 72.8777, "timezone_offset_hours": 5.5, "city": "Mumbai"},
    "Sydney-2025": {"date": "31/12/2025", "time": "18:45:00", "lat": -33.8688,
                    "lon": 151.2093, "timezone_offset_hours": 11, "city": "Sydney"},
}

KARAKA_RE = re.compile(r"\('([^']+)',\s*(\d+)\)")


def map_lord(raw):
    """Oracle lord string -> Rust-comparable form."""
    if not isinstance(raw, str):
        return str(raw)
    m = KARAKA_RE.fullmatch(raw.strip())
    if m:
        return f"{m.group(1)}:{PLANETS[int(m.group(2))]}"
    return raw


def parse_iso(s):
    return datetime.fromisoformat(s)


def hours_between(a, b):
    return (a - b).total_seconds() / 3600.0


def compute_lagnas():
    """Lagna longitude per sample from the oracle (chart_core ascendant)."""
    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as service
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as service): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    out = {}
    with service.COMPUTE_LOCK:
        for label, birth in BIRTHS.items():
            with contextlib.redirect_stdout(io.StringIO()):
                result, _ctx, _longs, _by_name = service.chart_core(dict(birth), PROFILE)
            out[label] = float(result["ascendant"]["degree"])
    return out


class Harness:
    def __init__(self):
        env = dict(os.environ)
        env["EPHE_DIR"] = EPHE_DIR
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "-p", "jyotish-dashas", "--example", "parity_graha"],
            cwd=str(ROOT), env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, bufsize=1,
        )

    def query(self, mode, jd_ut, tz, lagna_deg, system, lat=None, lon=None):
        if mode == "P":
            q = f"P {jd_ut!r} {tz!r} {lat!r} {lon!r} {lagna_deg!r} {system}"
        else:
            q = f"{mode} {jd_ut!r} {tz!r} {lagna_deg!r} {system}"
        lines = []
        try:
            self.proc.stdin.write(q + "\n")
            self.proc.stdin.flush()
            while True:
                ans = self.proc.stdout.readline()
                if not ans:
                    lines.append("EOF-NO-END")
                    break
                ans = ans.strip()
                if ans == "END":
                    break
                lines.append(ans)
        except (BrokenPipeError, OSError) as exc:
            lines.append(f"COMM-ERROR {exc}")
        return lines

    def close(self):
        try:
            if self.proc.stdin and not self.proc.stdin.closed:
                self.proc.stdin.close()
        except OSError:
            pass
        try:
            return self.proc.wait(timeout=300)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            return self.proc.wait(timeout=10)


def parse_answer(lines):
    """-> (bal_repr, mds, ads, errs); mds=(lord,start,end), ads=(md,ad,start,end)."""
    bal = None
    mds, ads, errs = [], [], []
    for ln in lines:
        tok = ln.split()
        if not tok:
            continue
        if tok[0] == "BAL":
            bal = ln[4:] if len(ln) > 4 else ""
        elif tok[0] == "MD" and len(tok) == 4:
            mds.append((tok[1], tok[2], tok[3]))
        elif tok[0] == "AD" and len(tok) == 5:
            ads.append((tok[1], tok[2], tok[3], tok[4]))
        elif tok[0] == "ERR":
            errs.append(ln)
        else:
            errs.append(f"unexpected line: {ln!r}")
    return bal, mds, ads, errs


def compare_periods(got, exp_periods):
    """got: [(lord,start,end)]; exp: vector dicts. Returns dict of metrics."""
    exp_lords = [map_lord(p.get("lord")) for p in exp_periods]
    got_lords = [g[0] for g in got]
    sdiffs, ediffs = [], []
    for g, e in zip(got, exp_periods):
        try:
            sdiffs.append(hours_between(parse_iso(g[1]), parse_iso(e["start"])))
        except Exception:
            sdiffs.append(float("nan"))
        if e.get("end") is not None and g[2] != "-":
            try:
                ediffs.append(hours_between(parse_iso(g[2]), parse_iso(e["end"])))
            except Exception:
                pass
    last_none_ok = (bool(got) and bool(exp_periods)
                    and exp_periods[-1].get("end") is None and got[-1][2] == "-")
    return {
        "seq_ok": exp_lords == got_lords,
        "exp_lords": exp_lords, "got_lords": got_lords,
        "sdiffs": sdiffs, "ediffs": ediffs,
        "max_start_h": max((abs(d) for d in sdiffs), default=float("nan")),
        "max_end_h": max((abs(d) for d in ediffs), default=float("nan")),
        "last_none_ok": last_none_ok,
    }


def main():
    with open(GRAHA_VECTORS, encoding="utf-8") as fh:
        graha = json.load(fh)
    with open(PAN_VECTORS, encoding="utf-8") as fh:
        pan = {s["label"]: s for s in json.load(fh)["samples"]}

    print("Computing lagna per sample via oracle service.chart_core ...")
    lagnas = compute_lagnas()
    print("lagnas (sidereal deg):", {k: round(v, 6) for k, v in lagnas.items()})

    harness = Harness()
    system_rows = []
    issues = []
    kaala_detail = []
    try:
        for system, per_sample in graha["systems"].items():
            sys_max_start = 0.0
            sys_max_end = 0.0
            seq_all = True
            last_all = True
            for label, entry in per_sample.items():
                if "error" in entry:
                    issues.append(f"{system}/{label}: vector itself is an error: {entry['error']}")
                    seq_all = False
                    continue
                p = pan[label]
                tz = float(entry_tz(p, label))
                if system == "Kaala":
                    lines = harness.query("P", float(p["jd_ut"]), tz,
                                          float(lagnas[label]), system,
                                          float(p["birth"]["lat"]), float(p["birth"]["lon"]))
                else:
                    lines = harness.query("G", float(p["jd_ut"]), tz,
                                          float(lagnas[label]), system)
                bal, mds, ads, errs = parse_answer(lines)
                if errs:
                    issues.append(f"{system}/{label}: harness errors {errs}")
                cmp_ = compare_periods(mds, entry["periods"])
                seq_all = seq_all and cmp_["seq_ok"]
                last_all = last_all and cmp_["last_none_ok"]
                if cmp_["max_start_h"] == cmp_["max_start_h"]:
                    sys_max_start = max(sys_max_start, cmp_["max_start_h"])
                if cmp_["max_end_h"] == cmp_["max_end_h"]:
                    sys_max_end = max(sys_max_end, cmp_["max_end_h"])
                if not cmp_["seq_ok"]:
                    issues.append(f"{system}/{label} lord sequence: "
                                  f"expected {cmp_['exp_lords']}, got {cmp_['got_lords']}")
                if not cmp_["last_none_ok"]:
                    issues.append(f"{system}/{label} last end: expected both null, "
                                  f"rust last end={mds[-1][2] if mds else 'NO MDs'}")
                if cmp_["max_start_h"] > MAX_START_H:
                    issues.append(f"{system}/{label} MD start diffs (h, rust-oracle): "
                                  + ", ".join(f"{d:+.2f}" for d in cmp_["sdiffs"]))
                if system == "Kaala":
                    # First-MD duration comparison (equinox approximation).
                    def dur_years(per):
                        if per.get("end") is None:
                            return None
                        return ((parse_iso(per["end"]) - parse_iso(per["start"]))
                                .total_seconds() / 86400.0 / 365.256364)
                    exp0 = dur_years(entry["periods"][0]) if entry["periods"] else None
                    got0 = None
                    if mds and mds[0][2] != "-":
                        got0 = ((parse_iso(mds[0][2]) - parse_iso(mds[0][1]))
                                .total_seconds() / 86400.0 / 365.256364)
                    kaala_detail.append((label, cmp_["sdiffs"][0] if cmp_["sdiffs"] else float("nan"),
                                         exp0, got0, cmp_["max_start_h"]))
            system_rows.append((system, seq_all, sys_max_start, sys_max_end, last_all))

        # ---- Depth-2 spot: Yogini + Ashtottari, Delhi ----
        d2_results = []
        for system, spot in graha["depth2_spot"].items():
            p = pan["Delhi-1990"]
            tz = float(BIRTHS["Delhi-1990"]["timezone_offset_hours"])
            lines = harness.query("D", float(p["jd_ut"]), tz,
                                  float(lagnas["Delhi-1990"]), system)
            bal, mds, ads, errs = parse_answer(lines)
            if errs:
                issues.append(f"depth2 {system}: harness errors {errs}")
            cmp_md = compare_periods(mds, spot["mahadashas"])
            exp_flat = [(x["md_lord"], x["ad_lord"]) for x in spot["antardashas_flat"]]
            got_flat = [(a[0], a[1]) for a in ads]
            flat_seq_ok = exp_flat == got_flat
            first_ad = None
            if ads and spot["antardashas_flat"]:
                g0, e0 = ads[0], spot["antardashas_flat"][0]
                first_ad = (hours_between(parse_iso(g0[2]), parse_iso(e0["ad_start"])),
                            hours_between(parse_iso(g0[3]), parse_iso(e0["ad_end"]))
                            if e0.get("ad_end") is not None and g0[3] != "-" else float("nan"))
            ok = (cmp_md["seq_ok"] and flat_seq_ok and cmp_md["last_none_ok"]
                  and first_ad is not None and abs(first_ad[0]) <= MAX_START_H)
            d2_results.append((system, ok, cmp_md["seq_ok"], flat_seq_ok,
                               cmp_md["max_start_h"], first_ad,
                               len(spot["antardashas_flat"]), len(ads)))
            if not ok:
                issues.append(f"depth2 {system}: MDseq ok={cmp_md['seq_ok']}, "
                              f"flatADseq ok={flat_seq_ok} "
                              f"(exp {len(exp_flat)} got {len(got_flat)}), "
                              f"first AD diffs h={first_ad}")
                if not flat_seq_ok:
                    issues.append(f"  depth2 {system} flat AD expected[:6]={exp_flat[:6]} "
                                  f"got[:6]={got_flat[:6]}")
    finally:
        rc = harness.close()

    print("\n=== Per-system results (depth=1; max over 3 samples) ===")
    print(f"{'system':<26} {'seq':>6} {'maxStart_h':>11} {'maxEnd_h':>10} {'lastNone':>9}")
    for system, seq_ok, ms, me, last_ok in system_rows:
        flag = ""
        if not seq_ok or ms > MAX_START_H or not last_ok:
            flag = "  <-- FAIL"
        print(f"{system:<26} {str(seq_ok):>6} {ms:11.4f} {me:10.4f} {str(last_ok):>9}{flag}")

    print("\n=== Kaala detail (place-aware sunrise/sunset path) ===")
    for label, first_h, exp_dur, got_dur, max_h in kaala_detail:
        dd = (got_dur - exp_dur) if (exp_dur is not None and got_dur is not None) else float("nan")
        print(f"{label}: first-start diff {first_h:+.3f} h; max start diff {max_h:.3f} h; "
              f"first MD duration oracle={exp_dur:.6f} yr rust={got_dur:.6f} yr "
              f"(diff {dd:+.6f} yr)" if exp_dur is not None and got_dur is not None
              else f"{label}: first-start diff {first_h:+.3f} h; max start diff {max_h:.3f} h; "
                   f"durations oracle={exp_dur} rust={got_dur}")

    print("\n=== Depth-2 spot (Delhi) ===")
    for (system, ok, md_ok, flat_ok, max_h, first_ad, nexp, ngot) in d2_results:
        fa = "n/a" if first_ad is None else f"start {first_ad[0]:+.3f} h, end {first_ad[1]:+.3f} h"
        print(f"{system}: {'PASS' if ok else 'FAIL'}  MDseq={md_ok} flatADseq={flat_ok} "
              f"(exp {nexp} ADs, got {ngot})  MD max start diff {max_h:.4f} h  first AD diffs: {fa}")

    print(f"\nharness exit code: {rc}")
    for i in issues:
        print("  ISSUE:", i)

    seq_all_ok = all(r[1] for r in system_rows)
    last_all_ok = all(r[4] for r in system_rows)
    starts_ok = all(r[2] <= MAX_START_H for r in system_rows)
    d2_ok = all(r[1] for r in d2_results)
    passed = seq_all_ok and last_all_ok and starts_ok and d2_ok and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL (sign-off criteria not met)")
    return 0 if passed else 1


def entry_tz(pan_sample, label):
    # tz from panchanga sample birth (same birth dicts as gen script).
    b = pan_sample.get("birth") or BIRTHS[label]
    return float(b["timezone_offset_hours"])


if __name__ == "__main__":
    sys.exit(main())
