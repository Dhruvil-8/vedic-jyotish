"""Annual epoch-lagna re-check: place-aware annual_dasha_rows_at_place vs
annual_vectors.json + live oracle spot-check (Delhi Patyayini yc33).

Harness: cargo run -q -p jyotish-annual --example parity_annual_place
  AP <jd_ut> <tz> <lat> <lon> <system> <years_completed>  (place-aware)
  A  <jd_ut> <tz> <lagna_deg> <system> <years_completed> (legacy)
jd_ut from panchanga_vectors; lagna for legacy mode via chart_core.

Gates: Patyayini/VN MD sequences exact incl 'L' position, first start
<=1 h, max start diff reported; Mudda place==legacy identical rows.
Exit 0 iff all gated comparisons pass.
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
VECTORS = ROOT / "parity" / "annual_vectors.json"
PAN_VECTORS = ROOT / "parity" / "panchanga_vectors.json"
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean"}
MAX_H = 1.0


def parse_iso(s):
    return datetime.fromisoformat(str(s).strip())


def hours_between(a, b):
    return (a - b).total_seconds() / 3600.0


class Harness:
    def __init__(self):
        env = dict(os.environ)
        env["EPHE_DIR"] = EPHE_DIR
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-annual/Cargo.toml",
             "--example", "parity_annual_place"],
            cwd=str(ROOT), env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, encoding="utf-8", bufsize=1,
        )

    def _until_end(self):
        lines = []
        while True:
            ans = self.proc.stdout.readline()
            if not ans:
                lines.append("EOF-NO-END")
                break
            ans = ans.strip()
            if ans == "END":
                break
            lines.append(ans)
        return lines

    def query_ap(self, jd_ut, tz, lat, lon, system, yc):
        self.proc.stdin.write(f"AP {jd_ut!r} {tz!r} {lat!r} {lon!r} {system} {yc}\n")
        self.proc.stdin.flush()
        return self._until_end()

    def query_a(self, jd_ut, tz, lagna_deg, system, yc):
        self.proc.stdin.write(f"A {jd_ut!r} {tz!r} {lagna_deg!r} {system} {yc}\n")
        self.proc.stdin.flush()
        return self._until_end()

    def close(self):
        try:
            if self.proc.stdin and not self.proc.stdin.closed:
                self.proc.stdin.close()
        except OSError:
            pass
        try:
            return self.proc.wait(timeout=180)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            return self.proc.wait(timeout=10)


def select_flat(rows):
    if not rows:
        return [], [], []
    mds, seen = [], set()
    for r in rows:
        md = r[0][0]
        if md not in seen:
            seen.add(md)
            mds.append(((md,), r[1], r[2]))
    first_md = rows[0][0][0]
    ads = []
    for r in rows:
        if r[0][0] != first_md:
            break
        ads.append(r)
    return mds, ads, mds + ads


def parse_rows(lines):
    rows, errs = [], []
    for ln in lines:
        t = ln.split()
        if t and t[0] == "ROW" and len(t) == 4:
            rows.append((tuple(t[1].split(",")), t[2], t[3]))
        elif t and t[0] == "ERR":
            errs.append(ln)
        elif ln == "EOF-NO-END":
            errs.append(ln)
    return rows, errs


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        data = json.load(fh)
    with open(PAN_VECTORS, encoding="utf-8") as fh:
        pan = {s["label"]: s for s in json.load(fh)["samples"]}
    profile = data.get("profile") or PROFILE

    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as svc
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as svc): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    # Live oracle spot-check (guard against stale vectors): Delhi Patyayini yc33
    delhi = next(s for s in data["samples"] if s["label"] == "Delhi-1990")
    with svc.COMPUTE_LOCK:
        with contextlib.redirect_stdout(io.StringIO()):
            live = svc.annual_dasha(dict(delhi["birth"]), profile, "patyayini", 33)
    live_periods = live.get("periods") or []
    live_lords = [p.get("lord") for p in live_periods]
    vec_pats = delhi["systems"]["patyayini"]["periods_flat"]
    vec_md = [e["lord"] for e in vec_pats if len(e["lords_path"]) == 1]
    live_first = live_periods[0].get("start") if live_periods else None
    vec_first = vec_pats[0]["start"] if vec_pats else None
    print(f"ORACLE SPOT Delhi Patyayini yc33: live MD lords={live_lords}")
    print(f"  vectors MD lords={vec_md} match={live_lords == vec_md}")
    print(f"  live first start={live_first} vectors first start={vec_first}")
    oracle_spot_ok = live_lords == vec_md

    print("Computing lagnas via oracle chart_core ...")
    lagnas = {}
    with svc.COMPUTE_LOCK:
        for s in data["samples"]:
            with contextlib.redirect_stdout(io.StringIO()):
                result, _c, _l, _b = svc.chart_core(dict(s["birth"]), profile)
            lagnas[s["label"]] = float(result["ascendant"]["degree"])

    harness = Harness()
    issues = []
    table = []
    try:
        cases = []
        for s in data["samples"]:
            cases.append((s["label"], "patyayini", int(s["years_completed"])))
            cases.append((s["label"], "varsha_narayana", int(s["years_completed"])))
        cases.append(("Delhi-1990", "mudda", 33))

        by_label = {s["label"]: s for s in data["samples"]}
        for label, system, yc in cases:
            s = by_label[label]
            b = s["birth"]
            tz = float(b["timezone_offset_hours"])
            jd_ut = float(pan[label]["jd_ut"])
            lines = harness.query_ap(jd_ut, tz, float(b["lat"]), float(b["lon"]), system, yc)
            rows, errs = parse_rows(lines)
            if errs:
                issues.append(f"{label}/{system} AP: harness errors {errs[:2]}")
            exp = s["systems"][system]["periods_flat"]
            exp_seq = [(tuple(e["lords_path"]), e["start"]) for e in exp]
            _m, _a, sel = select_flat(rows)
            got_seq = [(r[0], r[1]) for r in sel]
            seq_ok = [g[0] for g in got_seq] == [e[0] for e in exp_seq]
            diffs = []
            for (el, es), (gl, gs) in zip(exp_seq, got_seq):
                if el != gl:
                    continue
                try:
                    diffs.append(hours_between(parse_iso(gs), parse_iso(es)))
                except Exception:
                    pass
            max_h = max((abs(d) for d in diffs), default=float("nan"))
            first_h = diffs[0] if diffs else float("nan")
            exp_mds = [e["lords_path"][0] for e in exp if len(e["lords_path"]) == 1]
            got_mds = [g[0][0] for g in got_seq if len(g[0]) == 1]
            l_exp = exp_mds.index("L") if "L" in exp_mds else None
            l_got = got_mds.index("L") if "L" in got_mds else None
            ok = seq_ok and max_h <= MAX_H
            table.append((label, system, yc, ok, seq_ok, max_h, first_h, l_exp, l_got))
            print(f"[{label} {system} yc={yc}] seq={'PASS' if seq_ok else 'FAIL'} "
                  f"max_start={max_h:.4f}h first={first_h:+.4f}h Lpos exp={l_exp} got={l_got}")
            if not seq_ok:
                issues.append(f"{label}/{system} seq: exp {[e[0] for e in exp_seq]}, got {[g[0] for g in got_seq]}")
            if max_h == max_h and max_h > MAX_H:
                issues.append(f"{label}/{system}: max start diff {max_h:.3f}h > {MAX_H}")

        # Mudda invariance: AP rows == legacy A rows (Delhi yc33)
        s = by_label["Delhi-1990"]
        b = s["birth"]
        tz = float(b["timezone_offset_hours"])
        jd_ut = float(pan["Delhi-1990"]["jd_ut"])
        ap_rows, _ = parse_rows(harness.query_ap(jd_ut, tz, float(b["lat"]), float(b["lon"]), "mudda", 33))
        a_rows, _ = parse_rows(harness.query_a(jd_ut, tz, lagnas["Delhi-1990"], "mudda", 33))
        inv_ok = ap_rows == a_rows and len(ap_rows) > 0
        print(f"Mudda AP==legacy identical rows: {inv_ok} (n={len(ap_rows)} vs {len(a_rows)})")
        if not inv_ok:
            issues.append("Mudda at_place != legacy rows")
    finally:
        rc = harness.close()

    print(f"\nharness exit code: {rc}")
    print(f"oracle spot (Delhi Patyayini vs vectors): {'PASS' if oracle_spot_ok else 'FAIL'}")
    print(f"issues: {len(issues)}")
    for i in issues[:20]:
        print("  ISSUE:", i)
    passed = not issues and oracle_spot_ok and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
