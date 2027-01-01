"""Independent Rasi-dasha parity check: jyotish-rasi-dashas vs live oracle
app.service.dasha_periods (Lahiri/Mean) for all 27 registry systems x
3 samples at depth=1, plus narayana/kalachakra Delhi depth=2 spot.

Rust side: `cargo run -q --manifest-path crates/jyotish-rasi-dashas/Cargo.toml
--example parity_rasi` (real Swiss backend):
  R <jd_ut> <tz> <lagna_deg> <system_key> <depth>
    -> ROW <lords csv> <start_iso> <dur_or_-> ... END  (or ERR ...)
jd_ut from panchanga_vectors.json; lagna_deg computed live via
service.chart_core ascendant. Rust flat rows are pivoted in Python the
same way service._pivot_periods does (group by lord tuple prefix,
first-encounter order) before comparing MD sequences/starts to the
oracle's pivoted periods.

Special cases:
  * varnada/chakra: expect Rust ERR "not yet implemented: <system>".
  * moola_rasi/nirayana: ALSO compared against direct module rows
    (robust re-normalisation that parses their 24h-clock string starts
    instead of dropping them like service._normalize_rows). Match
    against the MODULE = pass (documented service-normalize bug);
    service period counts are reported for the record.
  * unknown system: expect Rust ERR.

PASS criteria: implemented 25 systems MD sequences exact on all samples,
max MD start diff <= 24 h (moola/nirayana judged module-direct), depth-2
spots match, stubs Err, harness exit 0. Exit 0 iff met.
"""
import contextlib
import copy
import inspect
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
PAN_VECTORS = ROOT / "parity" / "panchanga_vectors.json"
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean"}
SIGN_CODES = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"]
MAX_START_H = 24.0

# Registry keys (app/service.py RASI_DASHAS, lines 601-631) in order.
SYSTEMS = ["narayana", "sudasa", "drig", "shoola", "niryaana", "kalachakra",
           "chara", "lagna_kendradi", "kendradi_rasi", "brahma", "mandooka",
           "padhanadhamsa", "sthira", "trikona", "varnada", "yogardha",
           "lagnamsaka", "paryaaya", "tara_lagna", "sandhya", "raashiyanka",
           "chathurvidha_utthara", "moola_rasi", "nirayana", "navamsa",
           "karaka_kendraadhi", "chakra"]
STUBS = {"varnada", "chakra"}
MODULE_DIRECT = {"moola_rasi", "nirayana"}


def parse_iso(s):
    s = str(s).strip()
    try:
        return datetime.fromisoformat(s)
    except ValueError:
        pass
    for fmt in ("%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%d"):
        try:
            return datetime.strptime(s, fmt)
        except ValueError:
            continue
    raise ValueError(f"unparseable ISO: {s!r}")


def hours_between(a, b):
    return (a - b).total_seconds() / 3600.0


class Harness:
    def __init__(self):
        env = dict(os.environ)
        env["EPHE_DIR"] = EPHE_DIR
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-rasi-dashas/Cargo.toml",
             "--example", "parity_rasi"],
            cwd=str(ROOT), env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, bufsize=1,
        )

    def query(self, jd_ut, tz, lagna_deg, system, depth):
        q = f"R {jd_ut!r} {tz!r} {lagna_deg!r} {system} {depth}"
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


def parse_rows(lines):
    rows, errs = [], []
    for ln in lines:
        if ln.startswith("ROW "):
            tok = ln.split()
            if len(tok) == 4:
                rows.append((tuple(tok[1].split(",")), tok[2], tok[3]))
            else:
                errs.append(f"bad ROW: {ln!r}")
        elif ln.startswith("ERR"):
            errs.append(ln)
        elif ln == "EOF-NO-END" or ln.startswith("COMM-ERROR"):
            errs.append(ln)
    return rows, errs


def pivot_flat(rows):
    """Pivot flat Rust rows like service._pivot_periods (group by lord
    tuple prefix, first-encounter order). Returns MD list:
    [{lord, start, ads:[{lord,start}]}] with starts as ISO strings."""
    mds = []
    by_md = {}
    for lords, start, _dur in rows:
        md = lords[0]
        if md not in by_md:
            node = {"lord": md, "start": start, "ads": [], "_ad_seen": set()}
            by_md[md] = node
            mds.append(node)
        node = by_md[md]
        if len(lords) >= 2 and lords[1] not in node["_ad_seen"]:
            node["_ad_seen"].add(lords[1])
            node["ads"].append({"lord": lords[1], "start": start})
    for n in mds:
        n.pop("_ad_seen")
    return mds


def robust_normalize(rows_raw, place, utils):
    """Replicate service._normalize_rows (lord_kind='sign') but parse
    string starts robustly (24h hour + AM/PM suffix) instead of dropping."""
    def map_tok(x):
        if isinstance(x, (int, float)) and 0 <= int(x) <= 11:
            return SIGN_CODES[int(x)]
        return str(x)

    out = []
    for r in rows_raw or []:
        if not isinstance(r, (list, tuple)) or len(r) < 2:
            continue
        if len(r) >= 4 and isinstance(r[2], (list, tuple, str)) and not isinstance(r[0], (list, tuple)):
            lords = (map_tok(r[0]), map_tok(r[1]))
            start = r[2]
        elif isinstance(r[0], (list, tuple)):
            lords = tuple(map_tok(x) for x in r[0])
            start = r[1]
        else:
            lords = (map_tok(r[0]),)
            start = r[1]
        if isinstance(start, (int, float)) and float(start) > 2400000:
            y, m, d, fh = utils.jd_to_local(float(start), place)
            start = (y, m, d, fh)
        elif isinstance(start, str):
            s = start.strip()
            parsed = None
            for fmt in ("%Y-%m-%d %I:%M:%S %p", "%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%d"):
                try:
                    dt = datetime.strptime(s, fmt)
                    parsed = (dt.year, dt.month, dt.day, dt.hour + dt.minute / 60 + dt.second / 3600)
                    break
                except ValueError:
                    continue
            if parsed is None:
                # Robust path: strip AM/PM suffix, parse 24h clock.
                s2 = re.sub(r"\s*(AM|PM)\s*$", "", s)
                for fmt in ("%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M", "%Y-%m-%d"):
                    try:
                        dt = datetime.strptime(s2, fmt)
                        parsed = (dt.year, dt.month, dt.day, dt.hour + dt.minute / 60 + dt.second / 3600)
                        break
                    except ValueError:
                        continue
            if parsed is None:
                continue
            start = parsed
        elif not (isinstance(start, (list, tuple)) and len(start) >= 3):
            continue
        out.append((lords, start))
    return out


def tuple_to_iso(t):
    y, m, d, fh = int(t[0]), int(t[1]), int(t[2]), float(t[3])
    secs = int(round(fh * 3600))
    hh, rem = divmod(secs, 3600)
    mm, ss = divmod(rem, 60)
    # fh is within-day by construction for jd_to_local starts modulo the
    # service's no-roll quirk; hh may be >=24 only in pathological cases,
    # which strptime-fromisoformat comparisons would flag via diffs.
    return f"{y:04d}-{m:02d}-{d:02d}T{hh:02d}:{mm:02d}:{ss:02d}"


def module_direct_rows(system, birth, depth, svc):
    """Call the underlying raasi module directly (service attempts logic),
    return robustly-normalised flat rows [(lords_tuple, start_tuple)]."""
    import importlib

    try:
        from jhora import utils
    except ImportError as _e:
        sys.exit(f"oracle import failed (from jhora import utils): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    module_path, candidates = svc.RASI_DASHAS[system]
    mod = importlib.import_module(module_path)
    fn = None
    for cand in candidates:
        if hasattr(mod, cand):
            fn = getattr(mod, cand)
            break
    if fn is None:
        raise RuntimeError(f"{module_path} exposes no entry point among {candidates}")
    params = list(inspect.signature(fn).parameters)
    level_kw = next((p for p in params if "level" in p), None)
    kwargs = {level_kw: depth} if level_kw else {}
    dob, tob, place, jd_local, _jd_utc, _tz = svc._birth_context(dict(birth))
    attempts = [(jd_local, place)] if params and params[0] == "jd" else [(dob, tob, place), (jd_local, place)]
    result = None
    last_exc = None
    for args in attempts:
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                result = fn(*args, **kwargs)
            break
        except TypeError as e:
            last_exc = e
            continue
    if result is None:
        raise RuntimeError(f"{module_path} call failed: {type(last_exc).__name__}: {last_exc}")
    if (isinstance(result, list) and result and isinstance(result[0], (list, tuple))
            and result[0] and isinstance(result[0][0], (list, tuple))):
        rows_raw = result
    elif isinstance(result, (list, tuple)) and len(result) >= 3 and isinstance(result[2], list):
        rows_raw = result[2]
    elif isinstance(result, (list, tuple)) and len(result) >= 2 and isinstance(result[1], list):
        rows_raw = result[1]
    else:
        rows_raw = result
    return robust_normalize(rows_raw, place, utils)


def main():
    with open(PAN_VECTORS, encoding="utf-8") as fh:
        pan = {s["label"]: s for s in json.load(fh)["samples"]}
    labels = ["Delhi-1990", "Mumbai-2000", "Sydney-2025"]
    births = {lb: pan[lb]["birth"] for lb in labels}

    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as svc
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as svc): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    print("Computing lagnas via oracle chart_core ...")
    lagnas = {}
    with svc.COMPUTE_LOCK:
        for lb in labels:
            with contextlib.redirect_stdout(io.StringIO()):
                result, _c, _l, _b = svc.chart_core(dict(births[lb]), PROFILE)
            lagnas[lb] = float(result["ascendant"]["degree"])
    print("lagnas:", {k: round(v, 6) for k, v in lagnas.items()})

    harness = Harness()
    system_rows = []
    issues = []
    mod_notes = []
    try:
        for system in SYSTEMS:
            sys_seq_ok = True
            sys_max_h = 0.0
            sys_note = ""
            for label in labels:
                p = pan[label]
                tz = float(p["birth"]["timezone_offset_hours"])
                jd_ut = float(p["jd_ut"])
                lines = harness.query(jd_ut, tz, lagnas[label], system, 1)
                rows, errs = parse_rows(lines)

                if system in STUBS:
                    expect = f"ERR not yet implemented: {system}"
                    # The crate error appends a " (use rasi_dasha_rows_at_place)"
                    # hint; accept the documented prefix.
                    stub_ok = any(e.startswith(expect) for e in errs) and not rows
                    sys_note = f"stub_ok={stub_ok} ({errs})"
                    if not stub_ok:
                        sys_seq_ok = False
                        issues.append(f"{system}/{label}: expected Err stub, got rows={len(rows)} errs={errs}")
                    continue

                if errs:
                    issues.append(f"{system}/{label}: harness errors {errs[:2]}")
                    sys_seq_ok = False
                    continue

                if system in MODULE_DIRECT:
                    # Judge vs direct module rows (robust), not service pivot.
                    with svc.COMPUTE_LOCK:
                        svc.setup_profile(PROFILE)
                        mrows = module_direct_rows(system, births[label], 1, svc)
                    exp_lords = [r[0] for r in mrows]
                    got_lords = [r[0] for r in rows]
                    seq_ok = exp_lords == got_lords
                    diffs = []
                    for (l1, s1), (l2, s2, _dur) in zip(mrows, rows):
                        if l1 != l2:
                            continue
                        try:
                            diffs.append(abs(hours_between(parse_iso(s2), parse_iso(tuple_to_iso(s1)))))
                        except Exception:
                            pass
                    max_h = max(diffs, default=float("nan"))
                    sys_max_h = max(sys_max_h, max_h if max_h == max_h else 0.0)
                    sys_seq_ok = sys_seq_ok and seq_ok
                    # service drop record
                    with svc.COMPUTE_LOCK:
                        svc.setup_profile(PROFILE)
                        with contextlib.redirect_stdout(io.StringIO()):
                            svc_res = svc.dasha_periods(dict(births[label]), PROFILE, system, depth=1)
                    sys_note = (f"module rows={len(mrows)} vs service periods="
                                f"{len(svc_res.get('periods') or [])}")
                    mod_notes.append(f"{system}/{label}: {sys_note}")
                    if not seq_ok:
                        issues.append(f"{system}/{label} MODULE lord seq mismatch: "
                                      f"exp {exp_lords[:6]}... got {got_lords[:6]}... "
                                      f"(lens {len(exp_lords)}/{len(got_lords)})")
                else:
                    with svc.COMPUTE_LOCK:
                        with contextlib.redirect_stdout(io.StringIO()):
                            res = svc.dasha_periods(dict(births[label]), PROFILE, system, depth=1)
                    periods = res.get("periods") or []
                    exp_lords = [str(x.get("lord")) for x in periods]
                    pivoted = pivot_flat(rows)
                    got_lords = [n["lord"] for n in pivoted]
                    seq_ok = exp_lords == got_lords
                    diffs = []
                    for pn, gn in zip(periods, pivoted):
                        try:
                            diffs.append(abs(hours_between(parse_iso(gn["start"]), parse_iso(pn["start"]))))
                        except Exception:
                            pass
                    max_h = max(diffs, default=float("nan"))
                    sys_max_h = max(sys_max_h, max_h if max_h == max_h else 0.0)
                    sys_seq_ok = sys_seq_ok and seq_ok
                    if not seq_ok:
                        issues.append(f"{system}/{label} MD seq: expected {exp_lords}, got {got_lords}")
                    if max_h == max_h and max_h > MAX_START_H:
                        issues.append(f"{system}/{label}: max start diff {max_h:.2f} h > {MAX_START_H}")
                if system in MODULE_DIRECT and max_h == max_h and max_h > MAX_START_H:
                    issues.append(f"{system}/{label} (module): max start diff {max_h:.2f} h > {MAX_START_H}")
            system_rows.append((system, sys_seq_ok, sys_max_h, sys_note))

        # ---- unknown system audit ----
        lines = harness.query(float(pan["Delhi-1990"]["jd_ut"]), 5.5,
                              lagnas["Delhi-1990"], "bogus_system", 1)
        _r, uerrs = parse_rows(lines)
        unknown_ok = any(e.startswith("ERR") and "bogus_system" in e for e in uerrs)
        print(f"\nUnknown-system audit: {'PASS' if unknown_ok else 'FAIL'} errs={uerrs}")

        # ---- depth-2 spot: narayana + kalachakra, Delhi ----
        d2_results = []
        for system in ("narayana", "kalachakra"):
            p = pan["Delhi-1990"]
            tz = float(p["birth"]["timezone_offset_hours"])
            lines = harness.query(float(p["jd_ut"]), tz, lagnas["Delhi-1990"], system, 2)
            rows, errs = parse_rows(lines)
            with svc.COMPUTE_LOCK:
                with contextlib.redirect_stdout(io.StringIO()):
                    res = svc.dasha_periods(dict(births["Delhi-1990"]), PROFILE, system, depth=2)
            periods = res.get("periods") or []
            exp_md = [str(x.get("lord")) for x in periods]
            exp_ads = [[str(a.get("lord")) for a in (x.get("antardashas") or [])] for x in periods]
            pivoted = pivot_flat(rows)
            got_md = [n["lord"] for n in pivoted]
            got_ads = [[a["lord"] for a in n["ads"]] for n in pivoted]
            md_ok = exp_md == got_md
            ad_ok = exp_ads == got_ads
            max_h = 0.0
            for pn, gn in zip(periods, pivoted):
                try:
                    max_h = max(max_h, abs(hours_between(parse_iso(gn["start"]), parse_iso(pn["start"]))))
                except Exception:
                    pass
            ok = md_ok and ad_ok and max_h <= MAX_START_H and not errs
            d2_results.append((system, ok, md_ok, ad_ok, max_h, len(exp_ads), len(got_ads)))
            if not ok:
                issues.append(f"depth2 {system}: MDseq ok={md_ok} ADseq ok={ad_ok} "
                              f"maxMDstart={max_h:.2f}h errs={errs[:2]}")
                if not ad_ok:
                    for i, (e, g) in enumerate(zip(exp_ads, got_ads)):
                        if e != g:
                            issues.append(f"  depth2 {system} MD{i} ADs expected {e[:6]}... got {g[:6]}...")
                            break
    finally:
        rc = harness.close()

    print("\n=== Per-system results (depth=1, max over 3 samples) ===")
    print(f"{'system':<26} {'seq_ok':>7} {'maxStart_h':>11}  note")
    for system, seq_ok, max_h, note in system_rows:
        tag = ""
        if system in STUBS:
            tag = "STUB"
        elif not seq_ok or (system not in MODULE_DIRECT and max_h > MAX_START_H):
            tag = "<-- FAIL"
        elif system in MODULE_DIRECT and max_h > MAX_START_H:
            tag = "<-- FAIL(module)"
        print(f"{system:<26} {str(seq_ok):>7} {max_h:11.4f}  {tag} {note}")
    for n in mod_notes:
        print("  module-direct:", n)
    print("\n=== Depth-2 spot (Delhi) ===")
    for (system, ok, md_ok, ad_ok, max_h, ne, ng) in d2_results:
        print(f"{system}: {'PASS' if ok else 'FAIL'} MDseq={md_ok} ADseq={ad_ok} "
              f"maxMDstart={max_h:.4f} h (MDs exp {ne} got {ng})")
    print(f"\nUnknown-system audit: {'PASS' if unknown_ok else 'FAIL'}")
    print(f"harness exit code: {rc}")
    for i in issues[:25]:
        print("  ISSUE:", i)
    if len(issues) > 25:
        print(f"  ... and {len(issues) - 25} more")

    implemented = [r for r in system_rows if r[0] not in STUBS]
    passed = (rc == 0 and unknown_ok
              and all(r[1] for r in implemented)
              and all(r[2] <= MAX_START_H for r in implemented)
              and all(r[1] for r in system_rows if r[0] in STUBS)
              and all(d[1] for d in d2_results))
    print("RESULT:", "PASS" if passed else "FAIL (sign-off criteria not met)")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
