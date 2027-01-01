"""Ashtakavarga-dasha parity: jyotish-dashas vs live app.service.dasha_periods
("Ashtakavarga Dasha", Lahiri/Mean) for Delhi + Mumbai at depth=1, plus
Delhi depth=2 first-MD children spot-check.

Rust harness: cargo run -q -p jyotish-dashas --example parity_ashtakavarga_dasha
  AV <jd_ut> <tz> <lagna_deg> <depth> -> ROW.../END
jd_ut from panchanga_vectors.json; lagna live via service.chart_core.
Exit 0 iff sequences exact, starts <=24h, durations <=0.05yr, depth2 spot ok.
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
PAN_VECTORS = ROOT / "parity" / "panchanga_vectors.json"
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean"}
MAX_H = 24.0
MAX_DUR = 0.05
TRUE_YEAR = 365.2585  # approx for oracle duration-from-starts conversion


def parse_iso(s):
    return datetime.fromisoformat(str(s).strip())


def hours_between(a, b):
    return (a - b).total_seconds() / 3600.0


class Harness:
    def __init__(self):
        env = dict(os.environ)
        env["EPHE_DIR"] = EPHE_DIR
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "-p", "jyotish-dashas", "--example", "parity_ashtakavarga_dasha"],
            cwd=str(ROOT), env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, encoding="utf-8", bufsize=1,
        )

    def query(self, jd_ut, tz, lagna_deg, depth):
        self.proc.stdin.write(f"AV {jd_ut!r} {tz!r} {lagna_deg!r} {depth}\n")
        self.proc.stdin.flush()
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


def parse_rows(lines):
    rows, errs = [], []
    for ln in lines:
        t = ln.split()
        if t and t[0] == "ROW" and len(t) == 4:
            rows.append((tuple(t[1].split(",")), t[2], float(t[3])))
        elif t and t[0] == "ERR":
            errs.append(ln)
        elif ln == "EOF-NO-END":
            errs.append(ln)
    return rows, errs


def pivot_md(rows):
    """Depth-1 flat -> pivoted MD list [(lord, start)] first-encounter."""
    seen, out = set(), []
    for lords, start, _d in rows:
        if lords[0] not in seen:
            seen.add(lords[0])
            out.append((lords[0], start))
    return out


def main():
    with open(PAN_VECTORS, encoding="utf-8") as fh:
        pan = {s["label"]: s for s in json.load(fh)["samples"]}
    samples = [
        ("Delhi-1990", {"date": "01/01/1990", "time": "12:34:00", "lat": 28.6139,
                        "lon": 77.209, "timezone_offset_hours": 5.5, "city": "Delhi"}),
        ("Mumbai-2000", {"date": "29/02/2000", "time": "23:59:00", "lat": 19.076,
                         "lon": 72.8777, "timezone_offset_hours": 5.5, "city": "Mumbai"}),
    ]

    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as svc
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as svc): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    print("Computing lagnas via oracle chart_core ...")
    lagnas = {}
    with svc.COMPUTE_LOCK:
        for label, birth in samples:
            with contextlib.redirect_stdout(io.StringIO()):
                result, _c, _l, _b = svc.chart_core(dict(birth), PROFILE)
            lagnas[label] = float(result["ascendant"]["degree"])
    print("lagnas:", {k: round(v, 6) for k, v in lagnas.items()})

    harness = Harness()
    issues = []
    try:
        for label, birth in samples:
            tz = float(birth["timezone_offset_hours"])
            jd_ut = float(pan[label]["jd_ut"])
            with svc.COMPUTE_LOCK:
                with contextlib.redirect_stdout(io.StringIO()):
                    res = svc.dasha_periods(dict(birth), PROFILE, "Ashtakavarga Dasha", depth=1)
            periods = res.get("periods") or []
            exp_lords = [str(p.get("lord")) for p in periods]
            exp_starts = [p.get("start") for p in periods]

            rows, errs = parse_rows(harness.query(jd_ut, tz, lagnas[label], 1))
            if errs:
                issues.append(f"{label}: harness errors {errs[:2]}")
            piv = pivot_md(rows)
            got_lords = [l for l, _s in piv]
            seq_ok = got_lords == exp_lords
            diffs = []
            for (gl, gs), es in zip(piv, exp_starts):
                try:
                    diffs.append(hours_between(parse_iso(gs), parse_iso(es)))
                except Exception:
                    pass
            max_h = max((abs(d) for d in diffs), default=float("nan"))
            # durations: rust flat durations (first occurrence per lord) vs oracle start spans
            dur_by_lord = {}
            for lords, _s, d in rows:
                dur_by_lord.setdefault(lords[0], d)
            max_dur_diff = 0.0
            for i, p in enumerate(periods[:-1]):
                if p.get("end") is None:
                    continue
                ora_dur = (parse_iso(p["end"]) - parse_iso(p["start"])).total_seconds() / 86400.0 / TRUE_YEAR
                got_dur = dur_by_lord.get(str(p.get("lord")))
                if got_dur is not None:
                    max_dur_diff = max(max_dur_diff, abs(got_dur - ora_dur))
            print(f"[{label}] seq={'PASS' if seq_ok else 'FAIL'} max_start={max_h:.4f}h "
                  f"max_dur_diff={max_dur_diff:.6f}yr lords={got_lords}")
            if not seq_ok:
                issues.append(f"{label} lord seq: expected {exp_lords}, got {got_lords}")
            if max_h == max_h and max_h > MAX_H:
                issues.append(f"{label}: max start diff {max_h:.2f}h > {MAX_H}")
            if max_dur_diff > MAX_DUR:
                issues.append(f"{label}: max duration diff {max_dur_diff:.4f}yr > {MAX_DUR}")

        # depth2 Delhi spot: first MD children
        label, birth = samples[0]
        tz = float(birth["timezone_offset_hours"])
        jd_ut = float(pan[label]["jd_ut"])
        with svc.COMPUTE_LOCK:
            with contextlib.redirect_stdout(io.StringIO()):
                res2 = svc.dasha_periods(dict(birth), PROFILE, "Ashtakavarga Dasha", depth=2)
        periods2 = res2.get("periods") or []
        exp_ads = [str(a.get("lord")) for a in (periods2[0].get("antardashas") or [])] if periods2 else []
        rows2, errs2 = parse_rows(harness.query(jd_ut, tz, lagnas[label], 2))
        first_md = rows2[0][0][0] if rows2 else None
        got_ads = [r[0][1] for r in rows2 if len(r[0]) >= 2 and r[0][0] == first_md]
        # first contiguous block only
        block = []
        for r in rows2:
            if r[0][0] != first_md:
                break
            if len(r[0]) >= 2:
                block.append(r[0][1])
        ad_ok = (block == exp_ads)
        print(f"[Delhi depth2] first-MD AD seq match: {ad_ok} exp={exp_ads} got={block} errs={errs2[:1]}")
        if not ad_ok:
            issues.append(f"depth2 Delhi AD seq: expected {exp_ads}, got {block}")
    finally:
        rc = harness.close()

    print(f"harness exit code: {rc}")
    print(f"issues: {len(issues)}")
    for i in issues:
        print("  ISSUE:", i)
    passed = not issues and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
