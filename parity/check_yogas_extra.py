"""Yogas omissions-closure independent checker.

Catalogue: live yoga.get_yoga_details vs Rust CAT harness on the 3
yoga_vectors samples (allow diffs only in CATALOGUE_EXCLUDED).
PP: 10 seeded structured-random charts, Python fresh *_from_planet_positions
calls (1-arg + navamsa-arg keys) vs Rust PP harness.
Raja: live get_raja_yoga_details Delhi vs Rust RAJA.
Never-emitted: sarpaganda_yoga + yukthi_155 absent in live catalogue for
3 samples; direct yukthi155 jd-wrapper call observed (expect TypeError).
Exit 0 iff catalogue/PP/Raja sets exact modulo documented exclusions.
"""
import contextlib
import io
import json
import os
import random
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
VECTORS = ROOT / "parity" / "yoga_vectors.json"
PROFILE = {"ayanamsa": "Lahiri", "node_type": "Mean"}
CAT_EXCLUDED = {"mahabhagya_yoga", "vanchana_chora_bheethi_yoga", "jada_yoga", "dhurmarana_yoga"}
NEVER = {"galakarna_yoga", "garuda_yoga", "kapata_yoga_204", "kshayaroga_yoga",
         "sarpaganda_yoga", "yukthi_samanwithavagmi_yoga_155"}


class Harness:
    def __init__(self):
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-yogas/Cargo.toml",
             "--example", "parity_yogas_catalogue"],
            cwd=str(ROOT), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, encoding="utf-8", bufsize=1)

    def query(self, line):
        self.proc.stdin.write(line + "\n"); self.proc.stdin.flush()
        out = []
        while True:
            a = self.proc.stdout.readline().strip()
            if a == "END" or not a:
                break
            out.append(a)
        return out

    def names(self, mode_args, lagna, positions, lagna_deg=10.0):
        # planet-9 lagna entry enables navamsa-lagna checkers (dharidhra_153 etc.)
        positions = list(positions) + [(9, lagna % 12, lagna_deg)]
        body = " ".join(f"{p},{s},{d!r}" for (p, s, d) in positions)
        if mode_args[0] == "TIT":
            line = f"TIT {mode_args[1]} {lagna} {len(positions)} {body}"
        else:
            line = f"{mode_args[0]} {lagna} {len(positions)} {body}"
        return [l.split()[0] for l in self.query(line)]

    def close(self):
        try:
            if self.proc.stdin and not self.proc.stdin.closed:
                self.proc.stdin.close()
        except OSError:
            pass
        try:
            return self.proc.wait(timeout=120)
        except subprocess.TimeoutExpired:
            self.proc.kill(); return self.proc.wait(timeout=10)


def present(res):
    if isinstance(res, (list, tuple)):
        if len(res) == 0:
            return False
        first = res[0]
        if isinstance(first, bool):
            return first
        return bool(res)
    return bool(res)


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        vec = json.load(fh)
    samples = []
    for s in vec["samples"]:
        lagna_sign = None; lagna_deg = 0.0; pos = []
        for idx, (sign, deg) in s["positions"]:
            if idx == "L":
                lagna_sign = int(sign); lagna_deg = float(deg)
            else:
                pos.append((int(idx), int(sign), float(deg)))
        samples.append((s["label"], s["birth"], lagna_sign, pos))

    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as svc
    except ImportError as e:
        sys.exit(f"oracle import failed: {e}")
    from jhora import utils
    from jhora.horoscope.chart import yoga as Y
    from jhora.horoscope.chart import raja_yoga as RY
    from jhora.panchanga import drik

    PORTED = None
    issues = []
    harness = Harness()
    try:
        # --- catalogue 3 samples ---
        for label, birth, lagna_sign, pos in samples:
            with svc.COMPUTE_LOCK:
                svc.setup_profile(PROFILE)
                _dob, _tob, place, jd_local, _ju, _tz = svc._birth_context(dict(birth))
                with contextlib.redirect_stdout(io.StringIO()):
                    results, _cnt, _tot = Y.get_yoga_details(jd_local, place)
                py_keys = set(results.keys())
                rust_names = set(harness.names(("CAT",), lagna_sign, pos))
                only_py = py_keys - rust_names
                only_rust = rust_names - py_keys
                allowed = only_py <= CAT_EXCLUDED and not only_rust
                print(f"[CAT {label}] py={len(py_keys)} rust={len(rust_names)} "
                      f"only_py={sorted(only_py)} only_rust={sorted(only_rust)} "
                      f"{'PASS' if allowed else 'FAIL'}")
                if not allowed:
                    issues.append(f"CAT {label}: only_py={sorted(only_py)} only_rust={sorted(only_rust)}")
                never_present = py_keys & NEVER
                print(f"  never-emitted present in py catalogue: {sorted(never_present)}")
                if "sarpaganda_yoga" in py_keys or "yukthi_samanwithavagmi_yoga_155" in py_keys:
                    issues.append(f"CAT {label}: never-emitted key present in Python")

        # --- yukthi155 direct wrapper behaviour (Delhi) ---
        label, birth, lagna_sign, pos = samples[0]
        with svc.COMPUTE_LOCK:
            _dob, _tob, place, jd_local, _ju, _tz = svc._birth_context(dict(birth))
            try:
                with contextlib.redirect_stdout(io.StringIO()):
                    r155 = Y.yukthi_samanwithavagmi_yoga_155_from_jd_place(jd_local, place)
                print(f"[yukthi155 direct] returned {r155!r} (no exception)")
            except Exception as e:
                print(f"[yukthi155 direct] raised {type(e).__name__}: {e}")
            # --- Raja Delhi ---
            with contextlib.redirect_stdout(io.StringIO()):
                rres, _rc, _rt = RY.get_raja_yoga_details(jd_local, place)
            py_raja = set(rres.keys()) if isinstance(rres, dict) else set()
            rust_raja = set(harness.names(("RAJA",), lagna_sign, pos))
            print(f"[RAJA Delhi] py={sorted(py_raja)} rust={sorted(rust_raja)} "
                  f"{'PASS' if py_raja == rust_raja else 'DIFF'}")
            if py_raja != rust_raja:
                issues.append(f"RAJA Delhi diff py_only={sorted(py_raja-rust_raja)} rust_only={sorted(rust_raja-py_raja)}")

        # --- PP random 10 ---
        import inspect
        from jhora import const as JC
        # PORTED keys from Rust const via a python-side copy: read classical.rs names? use msgs order minus NEVER minus CAT_EXCLUDED? PP includes catalogue-excluded keys except never-emitted.
        msgs = Y.get_yoga_resources()
        pp_keys = [k for k in msgs.keys() if k not in NEVER]
        PORTED = pp_keys
        rng = random.Random(20261211)
        pp_fail = 0
        for trial in range(10):
            lagna_sign = rng.randrange(12)
            positions = [(pid, rng.randrange(12), round(rng.uniform(0, 29.999), 6)) for pid in range(9)]
            pp = [["L", [lagna_sign, 10.0]]] + [[pid, [s, d]] for (pid, s, d) in positions]
            # navamsa pp from longitudes
            nav_pp = [["L", [drik.dasavarga_from_long(lagna_sign*30+10.0, 9)[0], drik.dasavarga_from_long(lagna_sign*30+10.0, 9)[1]]]]
            for (pid, s, d) in positions:
                lon = s*30+d
                h, a = drik.dasavarga_from_long(lon, 9)
                nav_pp.append([pid, [h, a]])
            py_present = set()
            pp_callable = set()
            for key in pp_keys:
                fn = getattr(Y, key + "_from_planet_positions", None)
                if fn is None:
                    fn = getattr(Y, key + "_from_planet_position", None)
                if fn is None:
                    continue
                pp_callable.add(key)
                try:
                    params = list(inspect.signature(fn).parameters)
                except (ValueError, TypeError):
                    continue
                # Positional pp (+ navamsa pp if 2nd param is navamsa);
                # all remaining params keep Python defaults (require_*=True,
                # method=1/None, natural_benefics=None semantics).
                args = [pp]
                if len(params) > 1 and "navamsa" in params[1]:
                    args.append(nav_pp)
                try:
                    with contextlib.redirect_stdout(io.StringIO()):
                        res = fn(*args)
                except Exception:
                    continue
                if present(res):
                    py_present.add(key)
            rust_all = set(harness.names(("PP",), lagna_sign, positions))
            rust_names = rust_all & pp_callable
            jd_only_emitted = sorted(rust_all - pp_callable)
            only_py = py_present - rust_names
            only_rust = rust_names - py_present
            print(f"  (jd-only keys emitted by Rust PP, CAT-covered: {jd_only_emitted[:6]}{'...' if len(jd_only_emitted)>6 else ''})")
            ok = not only_py and not only_rust
            if not ok:
                pp_fail += 1
                print(f"[PP trial{trial}] FAIL only_py={sorted(only_py)[:12]} only_rust={sorted(only_rust)[:12]}")
                issues.append(f"PP trial{trial}: only_py={sorted(only_py)[:8]} only_rust={sorted(only_rust)[:8]}")
            else:
                print(f"[PP trial{trial}] PASS n={len(py_present)}")
        print(f"PP failures: {pp_fail}/10")
    finally:
        rc = harness.close()
    print(f"harness exit: {rc}; issues: {len(issues)}")
    for i in issues:
        print("  ISSUE:", i)
    passed = not issues and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
