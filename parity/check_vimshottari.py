"""Independent Module-4a RE-CHECK: jyotish-core Vimshottari (TRUE_SIDEREAL_YEAR
Sun-arc boundaries, real Swiss backend) vs vimshottari_vectors.json.

Spawns `cargo run -q -p jyotish-core --example parity_dasha`:
  V <jd_ut> <tz> <depth> <tribhagi01>
    -> BAL / MD... / AD... / ROW... / END
The harness uses SwissEphemeris (Lahiri, PyJHora .se1 dir) +
jyotish_core::dashas::vimshottari_rows(eph, jd_ut, tz, depth, tribhagi);
jd_ut/tz per sample come from parity/panchanga_vectors.json.

Main check (8 samples, depth=3, tribhagi=0): MD lord sequence exact,
first-MD AD lord sequence exact, MD start diffs (hours, max) and end diffs
where the vector end is non-null, last-MD and last-AD ends are None ("-")
in BOTH, balance_ymd == balance_raw exact.

SIGN-OFF criteria: all sequences exact AND global max MD start diff <= 24 h
AND balance_ymd 8/8 exact AND last-sibling None matches. Exit 0 iff met.

Tribhagi spot-check (Delhi, depth=1): live oracle
service.vimshottari_dasha(Delhi, depth=1, tribhagi=True) under COMPUTE_LOCK
(pivoted) plus supplementary flat rows via
vimsottari.get_dhasa_bhukthi, compared element-wise against the Rust
harness flat ROW durations (goal tolerance 1e-6 yr; max diff reported).
"""
import contextlib
import io
import json
import os
import subprocess
import sys
from datetime import datetime
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
EPHE_DIR = os.environ.get("EPHE_DIR", os.path.join(os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")), "jhora", "data", "ephe"))
VIM_VECTORS = ROOT / "parity" / "vimshottari_vectors.json"
PAN_VECTORS = ROOT / "parity" / "panchanga_vectors.json"
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
MAX_START_H = 24.0
PLANETS = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]


def parse_iso(s):
    return datetime.fromisoformat(s)


def hours_between(a, b):
    return (a - b).total_seconds() / 3600.0


class Harness:
    def __init__(self):
        env = dict(os.environ)
        env["EPHE_DIR"] = EPHE_DIR
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "-p", "jyotish-dashas", "--example", "parity_dasha"],
            cwd=str(ROOT),
            env=env,
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
            bufsize=1,
        )

    def query_v(self, jd_ut, tz, depth, tribhagi):
        q = f"V {jd_ut!r} {tz!r} {depth} {tribhagi}"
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
    """-> (bal, bal_years, mds, ads, rows, errs); mds/ads entries are
    (lord, start_iso, end_iso_or_'-'); rows entries are (lordpath, dur|None)."""
    bal = bal_years = None
    mds, ads, rows, errs = [], [], [], []
    for ln in lines:
        tok = ln.split()
        if not tok:
            continue
        if tok[0] == "BAL" and len(tok) == 5:
            try:
                bal = (int(tok[1]), int(tok[2]), int(tok[3]))
                bal_years = float(tok[4])
            except ValueError:
                errs.append(f"unparseable BAL: {ln!r}")
        elif tok[0] in ("MD", "AD") and len(tok) == 4:
            (mds if tok[0] == "MD" else ads).append((tok[1], tok[2], tok[3]))
        elif tok[0] == "ROW" and len(tok) == 3:
            try:
                dur = None if tok[2] == "-" else float(tok[2])
            except ValueError:
                dur = None
                errs.append(f"unparseable ROW duration: {ln!r}")
            rows.append((tok[1], dur))
        elif tok[0] == "ERR":
            errs.append(ln)
        else:
            errs.append(f"unexpected line: {ln!r}")
    return bal, bal_years, mds, ads, rows, errs


def diffs_hours(got_pairs, exp_items, end_key="end"):
    """(start_diffs_h, end_diffs_h) lists; ends only where exp non-null
    and got is an ISO string."""
    sdiffs, ediffs = [], []
    for got, exp in zip(got_pairs, exp_items):
        try:
            sdiffs.append(hours_between(parse_iso(got[1]), parse_iso(exp["start"])))
        except Exception:
            sdiffs.append(float("nan"))
        if exp.get(end_key) is not None and got[2] != "-":
            try:
                ediffs.append(hours_between(parse_iso(got[2]), parse_iso(exp[end_key])))
            except Exception:
                pass
    return sdiffs, ediffs


def tribhagi_spotcheck(harness, delhi_pan, delhi_birth):
    print("\n=== Tribhagi spot-check (Delhi, depth=1, tribhagi=True) ===")
    tz = float(delhi_birth["timezone_offset_hours"])
    lines = harness.query_v(float(delhi_pan["jd_ut"]), tz, 1, 1)
    bal, bal_years, mds, ads, rows, errs = parse_answer(lines)
    rust_flat_durs = [d for _, d in rows]
    rust_flat_lords = [p for p, _ in rows]
    print(f"Rust: flat_rows={len(rows)} pivot_mds={len(mds)} balance_ymd={bal} "
          f"balance_years={bal_years}")
    print(f"Rust first3 flat lords={rust_flat_lords[:3]} "
          f"durations={[None if d is None else round(d, 10) for d in rust_flat_durs[:3]]}")
    print(f"Rust last MD end token: {mds[-1][2] if mds else '?'}")

    try:
        sys.path.insert(0, ORACLE_DIR)
        try:
            import app.service as service
        except ImportError as _e:
            sys.exit(f"oracle import failed (import app.service as service): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

        profile = {"ayanamsa": "Lahiri", "node_type": "Mean"}
        with service.COMPUTE_LOCK:
            with contextlib.redirect_stdout(io.StringIO()):
                result = service.vimshottari_dasha(
                    dict(delhi_birth), profile, depth=1, tribhagi=True)
            periods = result["periods"]
            print(f"Oracle(service pivoted): periods={len(periods)} "
                  f"balance_raw={result.get('engine_balance_raw')} "
                  f"last end={periods[-1].get('end')!r}")

            try:
                from jhora.horoscope.dhasa.graha import vimsottari
            except ImportError as _e:
                sys.exit(f"oracle import failed (from jhora.horoscope.dhasa.graha import vimsottari): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
            _dob, _tob, place, jd_local, _jd_utc, _tz = service._birth_context(
                dict(delhi_birth))
            with contextlib.redirect_stdout(io.StringIO()):
                _bal, orows = vimsottari.get_dhasa_bhukthi(
                    jd_local, place, dhasa_level_index=1,
                    use_tribhagi_variation=True)
            ora_flat = []
            for r in orows:
                lords = r[0]
                if isinstance(lords, (tuple, list)):
                    path = "/".join(
                        PLANETS[int(x)] if isinstance(x, (int, float)) and 0 <= int(x) < 9
                        else str(x) for x in lords)
                else:
                    path = str(lords)
                ora_flat.append((path, float(r[2]) if len(r) > 2 and r[2] is not None else None))
            print(f"Oracle(flat): rows={len(ora_flat)} first3={ora_flat[:3]}")
    except Exception as exc:
        print(f"TRIBHAGI ORACLE CALL FAILED: {exc!r}")
        return None

    same_lords = [p for p, _ in ora_flat] == rust_flat_lords
    pairs = [(o, r) for (_, o), (_, r) in zip(ora_flat, rows)
             if o is not None and r is not None]
    max_dur_diff = max((abs(o - r) for o, r in pairs), default=float("nan"))
    print(f"Flat lord sequences identical: {same_lords} "
          f"(oracle {len(ora_flat)} rows vs rust {len(rows)})")
    print(f"Flat duration max |diff|: {max_dur_diff:.3e} yr over {len(pairs)} paired rows "
          f"(goal <= 1e-6)")
    if not same_lords:
        print(f"  oracle lords[:5]={[p for p, _ in ora_flat[:5]]}")
        print(f"  rust   lords[:5]={rust_flat_lords[:5]}")
    return max_dur_diff


def main():
    with open(VIM_VECTORS, encoding="utf-8") as fh:
        vim = json.load(fh)
    with open(PAN_VECTORS, encoding="utf-8") as fh:
        pan = {s["label"]: s for s in json.load(fh)["samples"]}

    harness = Harness()
    rows_out = []
    global_max_start_h = 0.0
    global_max_end_h = 0.0
    global_max_ad_start_h = 0.0
    all_ok = True
    details = []
    tribhagi_max_dur = None
    try:
        for s in vim["samples"]:
            label = s["label"]
            p = pan[label]
            tz = float(s["birth"]["timezone_offset_hours"])
            lines = harness.query_v(float(p["jd_ut"]), tz, 3, 0)
            bal, bal_years, mds, ads, rows, errs = parse_answer(lines)

            exp_mds = s["mahadashas"]
            exp_ads = exp_mds[0]["antardashas"]
            md_seq_ok = [m[0] for m in mds] == [m["lord"] for m in exp_mds]
            ad_seq_ok = [a[0] for a in ads] == [a["lord"] for a in exp_ads]
            bal_ok = bal == tuple(int(x) for x in s["balance_raw"])
            last_md_none_ok = (bool(mds) and exp_mds[-1].get("end") is None
                               and mds[-1][2] == "-")
            last_ad_none_ok = (bool(ads) and exp_ads[-1].get("end") is None
                               and ads[-1][2] == "-")

            md_sdiffs, md_ediffs = diffs_hours(mds, exp_mds)
            ad_sdiffs, ad_ediffs = diffs_hours(ads, exp_ads)
            max_start_h = max((abs(d) for d in md_sdiffs), default=float("nan"))
            max_end_h = max((abs(d) for d in md_ediffs), default=float("nan"))
            max_ad_h = max((abs(d) for d in ad_sdiffs), default=float("nan"))
            for v in (max_start_h, max_end_h, max_ad_h):
                if v == v:
                    pass
            if max_start_h == max_start_h:
                global_max_start_h = max(global_max_start_h, max_start_h)
            if max_end_h == max_end_h:
                global_max_end_h = max(global_max_end_h, max_end_h)
            if max_ad_h == max_ad_h:
                global_max_ad_start_h = max(global_max_ad_start_h, max_ad_h)

            sample_ok = (md_seq_ok and ad_seq_ok and bal_ok and last_md_none_ok
                         and last_ad_none_ok and max_start_h <= MAX_START_H)
            if not sample_ok:
                all_ok = False
            rows_out.append({
                "label": label, "md_seq_ok": md_seq_ok, "ad_seq_ok": ad_seq_ok,
                "max_start_h": max_start_h, "max_end_h": max_end_h,
                "max_ad_h": max_ad_h, "bal_ok": bal_ok, "bal": bal,
                "exp_bal": s["balance_raw"], "bal_years": bal_years,
                "last_md_none_ok": last_md_none_ok, "last_ad_none_ok": last_ad_none_ok,
                "first_h": md_sdiffs[0] if md_sdiffs else float("nan"),
                "rows": len(rows),
            })
            if errs:
                details.append(f"{label}: harness errors {errs}")
            if not md_seq_ok:
                details.append(f"{label} MD lords: expected {[m['lord'] for m in exp_mds]}, "
                               f"got {[m[0] for m in mds]}")
            if not ad_seq_ok:
                details.append(f"{label} first-MD AD lords: expected {[a['lord'] for a in exp_ads]}, "
                               f"got {[a[0] for a in ads]}")
            if not bal_ok:
                details.append(f"{label} balance_ymd: expected {s['balance_raw']}, got {bal}")
            if not last_md_none_ok:
                details.append(f"{label} last MD end: expected None/'-' (vector null), "
                               f"got {mds[-1][2] if mds else 'NO MDs'}")
            if not last_ad_none_ok:
                details.append(f"{label} last AD end: expected None/'-' (vector null), "
                               f"got {ads[-1][2] if ads else 'NO ADs'}")
            if max_start_h > MAX_START_H:
                details.append(f"{label} MD start diffs (h): "
                               + ", ".join(f"{d:+.2f}" for d in md_sdiffs))

        delhi_pan = pan["Delhi-1990"]
        delhi_birth = next(s["birth"] for s in vim["samples"] if s["label"] == "Delhi-1990")
        tribhagi_max_dur = tribhagi_spotcheck(harness, delhi_pan, delhi_birth)
    finally:
        rc = harness.close()

    print("\n=== Per-sample results (depth=3, tribhagi=0, real Swiss backend) ===")
    print(f"{'sample':<16} {'MDseq':>6} {'ADseq':>6} {'maxStart_h':>11} {'maxEnd_h':>10} "
          f"{'maxAD_h':>9} {'bal':>5} {'lastMD':>7} {'lastAD':>7}  balance (rust vs oracle)")
    for r in rows_out:
        print(f"{r['label']:<16} {str(r['md_seq_ok']):>6} {str(r['ad_seq_ok']):>6} "
              f"{r['max_start_h']:11.4f} {r['max_end_h']:10.4f} {r['max_ad_h']:9.4f} "
              f"{str(r['bal_ok']):>5} {str(r['last_md_none_ok']):>7} {str(r['last_ad_none_ok']):>7}  "
              f"rust={r['bal']} oracle={r['exp_bal']} bal_years={r['bal_years']}")
    print(f"\nGLOBAL max |MD start diff|: {global_max_start_h:.4f} h (criterion <= {MAX_START_H:.0f} h)")
    print(f"GLOBAL max |MD end diff| (non-null ends): {global_max_end_h:.4f} h")
    print(f"GLOBAL max |first-MD AD start diff|: {global_max_ad_start_h:.4f} h")
    if tribhagi_max_dur is not None:
        print(f"TRIBHAGI flat duration max |diff|: {tribhagi_max_dur:.3e} yr (goal <= 1e-6)")
    print(f"harness exit code: {rc}")
    for d in details:
        print("  ISSUE:", d)
    passed = all_ok and global_max_start_h <= MAX_START_H and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL (sign-off criteria not met)")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
