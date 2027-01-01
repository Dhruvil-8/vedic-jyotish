"""Independent VERIFIER parity check: jyotish-rasi-dashas varnada/chakra
(place-aware) vs live oracle app.service.dasha_periods (Lahiri/Mean).

Rust side: crates/jyotish-rasi-dashas/examples/parity_varnada_chakra.rs
  VC <jd_ut> <tz> <lat> <lon> <lagna_deg> <system> [depth]
    -> ROW <lords csv> <start_iso> <dur> ... END  (or ERR ...)
  VN <jd_ut> <tz> <lagna_deg> <system> [depth]
    -> plain rasi_dasha_rows (varnada/chakra must Err mentioning at_place)
jd_ut from parity/panchanga_vectors.json; lagna via service.chart_core
ascendant under COMPUTE_LOCK.

Checks (depth=1, systems x {Delhi-1990, Mumbai-2000, Sydney-2025}):
  MD lord sequence exact; per-MD start diffs (hours, ISO local-naive);
  first-MD duration diff in years (oracle from start/end over
  365.256363004 d; Rust row duration_years); oracle last period has no
  'end' (Rust ROW protocol carries no end either).
Depth-2 spot (Delhi, both systems): first-MD antardasha lord sequences
  exact vs oracle periods[0].antardashas.
VN: varnada/chakra Err text mentions at_place; narayana VN sanity rows.

Gates: sequences exact, max start diff <= 24 h (expect ~0.01 h),
first-MD duration diff <= 0.05 y (sanity), VN stubs correct.
Run with Python 3.11 (has pyswisseph). Exit 0 iff all gates pass.
"""
import os
import contextlib
import io
import json
import subprocess
import sys
from datetime import datetime
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
PAN_VECTORS = ROOT / "parity" / "panchanga_vectors.json"
PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean",
           "house_system": "WholeSign", "dasha_year": "Sidereal365.256363004"}
LABELS = ["Delhi-1990", "Mumbai-2000", "Sydney-2025"]
SYSTEMS = ["varnada", "chakra"]
YEAR_DAYS = 365.256363004
MAX_START_H = 24.0
MAX_DUR_Y = 0.05


def parse_iso(s):
    return datetime.fromisoformat(str(s).strip())


class Harness:
    def __init__(self):
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path",
             "crates/jyotish-rasi-dashas/Cargo.toml",
             "--example", "parity_varnada_chakra"],
            cwd=str(ROOT), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, bufsize=1,
        )

    def query(self, q):
        rows, errs = [], []
        try:
            self.proc.stdin.write(q + "\n"); self.proc.stdin.flush()
            while True:
                ans = self.proc.stdout.readline()
                if not ans:
                    errs.append("EOF-NO-END"); break
                ans = ans.strip()
                if ans == "END":
                    break
                if ans.startswith("ROW "):
                    t = ans.split()
                    rows.append((tuple(t[1].split(",")), t[2], t[3]))
                elif ans.startswith("ERR"):
                    errs.append(ans)
                else:
                    errs.append(f"BADLINE {ans!r}")
        except (BrokenPipeError, OSError) as exc:
            errs.append(f"COMM-ERROR {exc}")
        return rows, errs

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


def main():
    with open(PAN_VECTORS, encoding="utf-8") as fh:
        pan = {s["label"]: s for s in json.load(fh)["samples"]}
    births = {lb: pan[lb]["birth"] for lb in LABELS}

    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as svc
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as svc): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    print("Computing lagnas via oracle chart_core ...")
    lagnas = {}
    with svc.COMPUTE_LOCK:
        for lb in LABELS:
            with contextlib.redirect_stdout(io.StringIO()):
                result, _c, _l, _b = svc.chart_core(dict(births[lb]), PROFILE)
            lagnas[lb] = float(result["ascendant"]["degree"])
    print("lagnas:", {k: round(v, 6) for k, v in lagnas.items()})

    def oracle_periods(label, system, depth):
        with svc.COMPUTE_LOCK:
            with contextlib.redirect_stdout(io.StringIO()):
                res = svc.dasha_periods(dict(births[label]), PROFILE, system, depth=depth)
        return res.get("periods") or []

    harness = Harness()
    issues = []
    table = []  # (system, label, seq_ok, max_start_h, first_dur_diff, n_rust, n_oracle)
    vn_results = []
    d2_results = []
    try:
        for system in SYSTEMS:
            for label in LABELS:
                p = pan[label]
                tz = float(p["birth"]["timezone_offset_hours"])
                lat = float(p["birth"]["lat"]); lon = float(p["birth"]["lon"])
                jd_ut = float(p["jd_ut"])
                rows, errs = harness.query(
                    f"VC {jd_ut!r} {tz!r} {lat!r} {lon!r} {lagnas[label]!r} {system} 1")
                periods = oracle_periods(label, system, 1)
                if errs or not rows:
                    issues.append(f"{system}/{label}: harness errs={errs} rows={len(rows)}")
                    table.append((system, label, False, float("nan"), float("nan"), len(rows), len(periods)))
                    continue
                exp_lords = [str(x.get("lord")) for x in periods]
                got_lords = [r[0][0] for r in rows]
                seq_ok = exp_lords == got_lords
                diffs = []
                for pn, r in zip(periods, rows):
                    diffs.append(abs((parse_iso(r[1]) - parse_iso(pn["start"])).total_seconds() / 3600.0))
                max_h = max(diffs, default=float("nan"))
                # first MD duration (years): oracle from start/end, Rust row field
                dur_diff = float("nan")
                if periods and "end" in periods[0] and rows[0][2] != "-":
                    o_dur = (parse_iso(periods[0]["end"]) - parse_iso(periods[0]["start"])).total_seconds() / 86400.0 / YEAR_DAYS
                    dur_diff = abs(float(rows[0][2]) - o_dur)
                # last end null: oracle node omits 'end'; Rust ROW carries no end
                last_end_null = bool(periods) and ("end" not in periods[-1])
                ok = seq_ok and max_h <= MAX_START_H and (dur_diff != dur_diff or dur_diff <= MAX_DUR_Y) and last_end_null
                if not seq_ok:
                    issues.append(f"{system}/{label} MD seq: exp {exp_lords} got {got_lords}")
                if max_h > MAX_START_H:
                    issues.append(f"{system}/{label}: max start diff {max_h:.4f} h > {MAX_START_H}")
                if dur_diff == dur_diff and dur_diff > MAX_DUR_Y:
                    issues.append(f"{system}/{label}: first MD dur diff {dur_diff:.6f} y > {MAX_DUR_Y}")
                if not last_end_null:
                    issues.append(f"{system}/{label}: oracle last period unexpectedly has end={periods[-1].get('end')!r}")
                table.append((system, label, seq_ok, max_h, dur_diff, len(rows), len(periods)))

        # ---- depth-2 spot: Delhi, first-MD AD sequences ----
        for system in SYSTEMS:
            p = pan["Delhi-1990"]
            tz = float(p["birth"]["timezone_offset_hours"])
            lat = float(p["birth"]["lat"]); lon = float(p["birth"]["lon"])
            rows, errs = harness.query(
                f"VC {float(p['jd_ut'])!r} {tz!r} {lat!r} {lon!r} {lagnas['Delhi-1990']!r} {system} 2")
            periods = oracle_periods("Delhi-1990", system, 2)
            exp_ads = [str(a.get("lord")) for a in (periods[0].get("antardashas") or [])] if periods else []
            first_md = periods[0].get("lord") if periods else None
            got_ads = [r[0][1] for r in rows if r[0] and r[0][0] == first_md]
            ad_ok = (exp_ads == got_ads) and not errs
            d2_results.append((system, ad_ok, exp_ads, got_ads))
            if not ad_ok:
                issues.append(f"depth2 {system} Delhi first-MD ADs: exp {exp_ads} got {got_ads} errs={errs}")

        # ---- VN err behaviour ----
        p = pan["Delhi-1990"]
        tz = float(p["birth"]["timezone_offset_hours"])
        for system in SYSTEMS:
            rows, errs = harness.query(f"VN {float(p['jd_ut'])!r} {tz!r} {lagnas['Delhi-1990']!r} {system} 1")
            ok = (not rows) and len(errs) == 1 and "at_place" in errs[0] and system in errs[0] \
                and "not yet implemented" in errs[0]
            vn_results.append((system, ok, errs))
            if not ok:
                issues.append(f"VN {system}: expected single at_place Err, got rows={len(rows)} errs={errs}")
        # VN sanity: a non-stub system still works through the plain API
        rows, errs = harness.query(f"VN {float(p['jd_ut'])!r} {tz!r} {lagnas['Delhi-1990']!r} narayana 1")
        vn_ok = bool(rows) and not errs
        vn_results.append(("narayana(sanity)", vn_ok, errs if not vn_ok else []))
        if not vn_ok:
            issues.append(f"VN narayana sanity failed: rows={len(rows)} errs={errs}")
    finally:
        rc = harness.close()

    print()
    print("=== Depth-1 (VC vs live oracle) ===")
    print(f"{'system':<9} {'sample':<14} {'seq':>6} {'maxStart_h':>12} {'durDiff_y':>11}  rows")
    for (system, label, seq_ok, max_h, dur_diff, nr, no) in table:
        print(f"{system:<9} {label:<14} {str(seq_ok):>6} {max_h:12.6f} {dur_diff:11.6f}  rust={nr} oracle={no}")
    for system in SYSTEMS:
        mx = max((r[3] for r in table if r[0] == system and r[3] == r[3]), default=float("nan"))
        md = max((r[4] for r in table if r[0] == system and r[4] == r[4]), default=float("nan"))
        print(f"  {system}: max start diff = {mx:.6f} h, max first-MD dur diff = {md:.6f} y")
    print()
    print("=== Depth-2 spot (Delhi first-MD ADs) ===")
    for (system, ok, exp_ads, got_ads) in d2_results:
        print(f"{system}: {'PASS' if ok else 'FAIL'}  exp={exp_ads}")
        print(f"{'':<9}      got={got_ads}")
    print()
    print("=== VN (place-less API) behaviour ===")
    for (system, ok, errs) in vn_results:
        print(f"{system}: {'PASS' if ok else 'FAIL'}  {errs}")
    print(f"\nharness exit code: {rc}")
    for i in issues:
        print("  ISSUE:", i)
    passed = (rc == 0 and not issues
              and all(r[2] for r in table)
              and all(r[1] for r in d2_results)
              and all(r[1] for r in vn_results))
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
