"""Independent Tajaka-module parity check vs tajaka_vectors.json (6 samples)
plus DIRECT saham.py oracle calls (hosted service wrapper returns {}).

Rust side: `cargo run -q -p jyotish-tajaka --example parity_tajaka`:
  T <jd_ut> <tz> <lat> <lon> <target_year>
    -> PRAVESH/LAGNA/MUNTHA/LORD/PLx9/SAHAMx36/YOGAKEYS/END
jd_ut per birth label from panchanga_vectors.json.

Comparisons per sample: pravesh instant diff (s, goal <=120), annual
lagna sign exact + longitude diff (goal <=0.01 deg), planets sign/house/
retro exact + full_degree diff (goal <=0.02), lord raw/error match,
muntha == (natal_lagna_sign + (target-birth)) % 12, yogas_detected
key sets equal. Sahams: direct jhora.horoscope.transit.saham calls at
the vector pravesh JD (local) with the service place, tolerance 0.01 deg,
all 6 samples.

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
VECTORS = ROOT / "parity" / "tajaka_vectors.json"
PAN_VECTORS = ROOT / "parity" / "panchanga_vectors.json"
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
SIGN_CODES = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"]
PRAVESH_TOL_S = 120.0
LAGNA_TOL = 0.01
PLANET_TOL = 0.02
SAHAM_TOL = 0.01


def ang_diff(a, b):
    d = abs(a - b) % 360.0
    return min(d, 360.0 - d)


def parse_iso(s):
    return datetime.fromisoformat(s)


class Harness:
    def __init__(self):
        env = dict(os.environ)
        env["EPHE_DIR"] = EPHE_DIR
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-tajaka/Cargo.toml",
             "--example", "parity_tajaka"],
            cwd=str(ROOT), env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, encoding="utf-8", bufsize=1,
        )

    def query(self, jd_ut, tz, lat, lon, target_year):
        self.proc.stdin.write(f"T {jd_ut!r} {tz!r} {lat!r} {lon!r} {target_year}\n")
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


def parse_answer(lines):
    out = {"planets": {}, "sahams": {}, "errs": []}
    for ln in lines:
        tok = ln.split()
        if not tok:
            continue
        if tok[0] == "PRAVESH" and len(tok) == 2:
            out["pravesh"] = tok[1]
        elif tok[0] == "LAGNA" and len(tok) == 3:
            out["lagna_sign"] = tok[1]
            out["lagna_lon"] = float(tok[2])
        elif tok[0] == "MUNTHA":
            out["muntha"] = int(tok[1])
        elif tok[0] == "LORD":
            out["lord_raw"] = tok[1]
            out["lord_err"] = " ".join(tok[2:]) if len(tok) > 2 else "-"
        elif tok[0] == "PL" and len(tok) == 6:
            out["planets"][tok[1]] = {
                "sign": tok[2], "full": float(tok[3]),
                "house": int(tok[4]), "retro": tok[5] == "1",
            }
        elif tok[0] == "SAHAM" and len(tok) == 3:
            out["sahams"][tok[1]] = float(tok[2])
        elif tok[0] == "YOGAKEYS":
            out["yoga_keys"] = set() if tok[1] == "-" else set(tok[1].split(","))
        elif tok[0] == "ERR":
            out["errs"].append(ln)
        else:
            out["errs"].append(f"unexpected line: {ln!r}")
    return out


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        data = json.load(fh)
    with open(PAN_VECTORS, encoding="utf-8") as fh:
        pan = {s["label"]: s for s in json.load(fh)["samples"]}
    profile = data.get("profile") or {"ayanamsa": "Lahiri", "node_type": "Mean"}

    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as svc
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as svc): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
    try:
        from jhora import const as jconst
    except ImportError as _e:
        sys.exit(f"oracle import failed (from jhora import const as jconst): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
    try:
        from jhora import utils
    except ImportError as _e:
        sys.exit(f"oracle import failed (from jhora import utils): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
    try:
        from jhora.horoscope.transit import saham as saham_mod
    except ImportError as _e:
        sys.exit(f"oracle import failed (from jhora.horoscope.transit import saham as saham_mod): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
    try:
        from jhora.panchanga import drik
    except ImportError as _e:
        sys.exit(f"oracle import failed (from jhora.panchanga import drik): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    harness = Harness()
    issues = []
    rows = []
    saham_max_overall = 0.0
    saham_over = []
    try:
        for s in data["samples"]:
            label = f"{s['label']}>{s['target_year']}"
            b = s["birth"]
            tz = float(b["timezone_offset_hours"])
            jd_ut = float(pan[s["label"]]["jd_ut"])
            ans = parse_answer(harness.query(
                jd_ut, tz, float(b["lat"]), float(b["lon"]), int(s["target_year"])))
            if ans["errs"]:
                issues.append(f"{label}: harness errors {ans['errs']}")

            # pravesh
            (vy, vm, vd), vtime = s["varsha_pravesh_local"]
            vh, vmi, vs = [int(x) for x in vtime.split(":")]
            exp_pravesh = datetime(vy, vm, vd, vh, vmi, vs)
            pravesh_diff_s = None
            if "pravesh" in ans:
                pravesh_diff_s = (parse_iso(ans["pravesh"]) - exp_pravesh).total_seconds()
                if abs(pravesh_diff_s) > PRAVESH_TOL_S:
                    issues.append(f"{label} pravesh: diff {pravesh_diff_s:+.1f}s > {PRAVESH_TOL_S}")
            else:
                issues.append(f"{label}: no PRAVESH line")

            # lagna
            lagna_diff = None
            if ans.get("lagna_sign") != s["annual_lagna"]["sign"]:
                issues.append(f"{label} lagna sign: expected {s['annual_lagna']['sign']}, "
                              f"got {ans.get('lagna_sign')}")
            if "lagna_lon" in ans:
                lagna_diff = ang_diff(ans["lagna_lon"], float(s["annual_lagna"]["longitude_deg"]))
                if lagna_diff > LAGNA_TOL:
                    issues.append(f"{label} lagna lon diff {lagna_diff:.6f} > {LAGNA_TOL}")

            # planets
            max_pl = 0.0
            for ep in s["planets"]:
                name = ep["name"]
                gp = ans["planets"].get(name)
                if gp is None:
                    issues.append(f"{label} planet {name}: MISSING")
                    continue
                d = ang_diff(gp["full"], float(ep["full_degree"]))
                max_pl = max(max_pl, d)
                if gp["sign"] != ep["sign"]:
                    issues.append(f"{label} planet {name} sign: expected {ep['sign']}, got {gp['sign']}")
                if gp["house"] != int(ep["house_from_annual_lagna"]):
                    issues.append(f"{label} planet {name} house: expected {ep['house_from_annual_lagna']}, got {gp['house']}")
                if gp["retro"] != bool(ep["retrograde"]):
                    issues.append(f"{label} planet {name} retro: expected {ep['retrograde']}, got {gp['retro']}")
                if d > PLANET_TOL:
                    issues.append(f"{label} planet {name} full diff {d:.6f} > {PLANET_TOL}")
            extra_pl = [n for n in ans["planets"] if n not in {p["name"] for p in s["planets"]}]
            if extra_pl:
                issues.append(f"{label}: extra planets {extra_pl}")

            # lord of the year
            exp_raw = s.get("lord_of_the_year_raw")
            exp_err = s.get("lord_of_the_year_error")
            lord_ok = True
            if exp_raw is None:
                if ans.get("lord_raw") != "-":
                    lord_ok = False
            else:
                if ans.get("lord_raw") != str(int(exp_raw)):
                    lord_ok = False
            if (exp_err or "-") != ans.get("lord_err", "-"):
                lord_ok = False
            if not lord_ok:
                issues.append(f"{label} LORD: expected raw={exp_raw} err={exp_err}, "
                              f"got raw={ans.get('lord_raw')} err={ans.get('lord_err')}")

            # muntha: classical natal lagna + completed years
            birth_year = int(str(b["date"]).split("/")[2])
            completed = int(s["target_year"]) - birth_year
            natal_sign = int(s["natal_lagna_sign"])
            exp_muntha = (natal_sign + completed) % 12
            muntha_ok = ans.get("muntha") == exp_muntha
            if not muntha_ok:
                issues.append(f"{label} MUNTHA: expected {exp_muntha} "
                              f"((natal sign {natal_sign} + completed {completed}) % 12), "
                              f"got {ans.get('muntha')}")

            # yoga keys
            exp_keys = set((s.get("yogas_detected") or {}).keys())
            if "yogas_detected_keys" in s:
                exp_keys = set(s["yogas_detected_keys"]) | exp_keys
                exp_keys &= set((s.get("yogas_detected") or {}).keys()) | set(s["yogas_detected_keys"])
                exp_keys = set(s["yogas_detected_keys"])
            yoga_ok = ans.get("yoga_keys") == exp_keys
            if not yoga_ok:
                issues.append(f"{label} YOGAKEYS: expected {sorted(exp_keys)}, "
                              f"got {sorted(ans.get('yoga_keys') or [])}")

            rows.append((label, pravesh_diff_s, lagna_diff, max_pl, lord_ok, muntha_ok, yoga_ok))

            # ---- direct saham oracle at vector pravesh JD ----
            with svc.COMPUTE_LOCK:
                svc.setup_profile(profile)
                _dob, _tob, place, _jl, _ju, _tz = svc._birth_context(dict(b))
                pravesh_jd_local = utils.julian_day_number(
                    drik.Date(vy, vm, vd), (vh, vmi, vs))
                oracle_sah = {}
                oracle_errs = []
                for sah in getattr(jconst, "_saham_list", []) or []:
                    fn = getattr(saham_mod, f"{sah}_saham", None)
                    if fn is None:
                        oracle_errs.append(f"{sah}: no fn")
                        continue
                    try:
                        with contextlib.redirect_stdout(io.StringIO()):
                            oracle_sah[sah] = float(fn(pravesh_jd_local, place)) % 360.0
                    except Exception as e:
                        oracle_errs.append(f"{sah}: {type(e).__name__}: {e}")
            got_sah = ans.get("sahams") or {}
            missing = [n for n in oracle_sah if n not in got_sah]
            extra = [n for n in got_sah if n not in oracle_sah]
            s_max = 0.0
            for name, exp_lon in oracle_sah.items():
                if name not in got_sah:
                    continue
                d = ang_diff(got_sah[name], exp_lon)
                s_max = max(s_max, d)
                if d > SAHAM_TOL:
                    saham_over.append(f"{label} saham {name}: diff {d:.6f} "
                                      f"(exp {exp_lon:.6f}, got {got_sah[name]:.6f})")
            saham_max_overall = max(saham_max_overall, s_max)
            print(f"[{label}] saham direct: oracle={len(oracle_sah)} rust={len(got_sah)} "
                  f"maxdiff={s_max:.6f} missing={missing} extra={extra} "
                  f"oracle_errs={oracle_errs[:3]}")
            if missing or extra:
                issues.append(f"{label} saham name sets differ: missing={missing} extra={extra}")
    finally:
        rc = harness.close()

    print("\n=== Per-sample table ===")
    print(f"{'sample':<22} {'pravesh_s':>11} {'lagna_deg':>10} {'maxPl_deg':>10} {'lord':>6} {'muntha':>7} {'yoga':>6}")
    for (label, ps, ld, mp, lord_ok, muntha_ok, yoga_ok) in rows:
        print(f"{label:<22} {ps if ps is None else round(ps, 1)!s:>11} "
              f"{ld if ld is None else round(ld, 6)!s:>10} {mp:10.6f} "
              f"{str(lord_ok):>6} {str(muntha_ok):>7} {str(yoga_ok):>6}")
    print(f"\nSAHAM direct-oracle overall max diff: {saham_max_overall:.6f} deg (tol {SAHAM_TOL})")
    for o in saham_over[:20]:
        print("  SAHAM-OVER:", o)
    if len(saham_over) > 20:
        print(f"  ... and {len(saham_over) - 20} more over-tolerance sahams")
    print(f"harness exit code: {rc}")
    print(f"issues: {len(issues)}")
    for i in issues[:25]:
        print("  ISSUE:", i)
    if len(issues) > 25:
        print(f"  ... and {len(issues) - 25} more")
    passed = not issues and not saham_over and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
