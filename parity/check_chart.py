"""Independent Chart-remainder parity check vs chart_vectors.json
(arudhas, bhava-madhya spans, varnada lagnas) for Delhi/Mumbai/Sydney.

Rust side: `cargo run -q -p jyotish-chart --example parity_chart`:
  C <lagna_deg> <hora_lagna_deg> <id,sign,deg x9>
    -> AR.../BH.../VD.../END
Hora Lagna per sample is computed live from the oracle
(drik.hora_lagna(jd_local, place) under the service lock/profile);
lagna_deg and planet positions come from the vectors.

Compares: arudha sign/lord/source_house/house_from_lagna exact,
bhava begin/madhya/end longitudes (goal <=0.01 deg) + per-house planet
sets exact, varnada V1..V12 sign exact + degree diff <=0.01 deg.

Exit 0 iff all gated comparisons pass.
"""
import os
import contextlib
import io
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
VECTORS = ROOT / "parity" / "chart_vectors.json"
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
SIGN_CODES = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"]
TOL = 0.01


def ang_diff(a, b):
    d = abs(a - b) % 360.0
    return min(d, 360.0 - d)


class Harness:
    def __init__(self):
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-chart/Cargo.toml",
             "--example", "parity_chart"],
            cwd=str(ROOT),
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, encoding="utf-8", bufsize=1,
        )

    def query(self, lagna_deg, hora_deg, planets9):
        triples = " ".join(f"{pid},{si},{deg!r}" for pid, si, deg in planets9)
        self.proc.stdin.write(f"C {lagna_deg!r} {hora_deg!r} {triples}\n")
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
    out = {"ar": {}, "bh": {}, "vd": {}, "errs": []}
    for ln in lines:
        tok = ln.split()
        if not tok:
            continue
        if tok[0] == "AR" and len(tok) == 6:
            out["ar"][tok[1]] = {
                "sign_idx": int(tok[2]), "lord": tok[3],
                "source_house": int(tok[4]), "house_from_lagna": int(tok[5]),
            }
        elif tok[0] == "BH" and len(tok) >= 5:
            out["bh"][int(tok[1])] = {
                "begin": float(tok[2]), "madhya": float(tok[3]), "end": float(tok[4]),
                "planets": tok[5].split(",") if len(tok) > 5 and tok[5] else [],
            }
        elif tok[0] == "VD" and len(tok) == 4:
            out["vd"][tok[1]] = (int(tok[2]), float(tok[3]))
        elif tok[0] == "ERR":
            out["errs"].append(ln)
        else:
            out["errs"].append(f"unexpected line: {ln!r}")
    return out


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        data = json.load(fh)
    samples = data["samples"]
    profile = data.get("profile") or {"ayanamsa": "Lahiri", "node_type": "Mean"}

    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as svc
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as svc): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
    try:
        from jhora.panchanga import drik
    except ImportError as _e:
        sys.exit(f"oracle import failed (from jhora.panchanga import drik): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    print("Computing Hora Lagna per sample via oracle drik.hora_lagna ...")
    horas = {}
    with svc.COMPUTE_LOCK:
        svc.setup_profile(profile)
        for s in samples:
            _dob, _tob, place, jd_local, _ju, _tz = svc._birth_context(dict(s["birth"]))
            with contextlib.redirect_stdout(io.StringIO()):
                hl = drik.hora_lagna(jd_local, place)
            horas[s["label"]] = (float(hl[0]) * 30.0 + float(hl[1])) % 360.0
    print("hora lagnas:", {k: round(v, 6) for k, v in horas.items()})

    harness = Harness()
    issues = []
    max_bhava = 0.0
    max_vd = 0.0
    rows = []
    try:
        for s in samples:
            label = s["label"]
            planets9 = [(int(e[0]), int(e[1][0]), float(e[1][1]))
                        for e in s["positions"] if e[0] != "L"]
            lagna_deg = float(s["lagna_deg"])
            ans = parse_answer(harness.query(lagna_deg, horas[label], planets9))
            if ans["errs"]:
                issues.append(f"{label}: harness errors {ans['errs'][:3]}")

            # arudhas exact
            ar_ok = True
            for i in range(1, 13):
                key = f"A{i}"
                exp = s["arudhas"][key]
                got = ans["ar"].get(key)
                if got is None:
                    issues.append(f"{label} {key}: MISSING")
                    ar_ok = False
                    continue
                exp_sign_idx = SIGN_CODES.index(exp["sign"])
                if (got["sign_idx"] != exp_sign_idx or got["lord"] != exp["lord"]
                        or got["source_house"] != int(exp["source_house"])
                        or got["house_from_lagna"] != int(exp["house_from_lagna"])):
                    issues.append(f"{label} {key}: expected sign={exp['sign']}({exp_sign_idx}) "
                                  f"lord={exp['lord']} src={exp['source_house']} hfl={exp['house_from_lagna']}, "
                                  f"got sign_idx={got['sign_idx']} lord={got['lord']} "
                                  f"src={got['source_house']} hfl={got['house_from_lagna']}")
                    ar_ok = False

            # bhava spans + planet sets
            bh_ok = True
            sample_max_bh = 0.0
            for exp_h in s["bhava_houses"]:
                h = int(exp_h["house"])
                got = ans["bh"].get(h)
                if got is None:
                    issues.append(f"{label} bhava house {h}: MISSING")
                    bh_ok = False
                    continue
                for field in ("begin", "madhya", "end"):
                    d = ang_diff(got[field], float(exp_h[field]["longitude_deg"]))
                    sample_max_bh = max(sample_max_bh, d)
                    if d > TOL:
                        issues.append(f"{label} bhava h{h} {field}: diff {d:.6f} > {TOL} "
                                      f"(exp {exp_h[field]['longitude_deg']}, got {got[field]:.6f})")
                        bh_ok = False
                exp_pl = list(exp_h.get("planets") or [])
                if set(got["planets"]) != set(exp_pl):
                    issues.append(f"{label} bhava h{h} planets: expected {exp_pl}, got {got['planets']}")
                    bh_ok = False
            max_bhava = max(max_bhava, sample_max_bh)

            # varnada V1..V12
            vd_ok = True
            sample_max_vd = 0.0
            for i in range(1, 13):
                key = f"V{i}"
                exp = s["varnada_lagnas"][key]
                got = ans["vd"].get(key)
                if got is None:
                    issues.append(f"{label} {key}: MISSING")
                    vd_ok = False
                    continue
                exp_sign = SIGN_CODES.index(exp["sign"])
                dlon = ang_diff(got[0] * 30.0 + got[1], float(exp["longitude_deg"]))
                sample_max_vd = max(sample_max_vd, dlon)
                if got[0] != exp_sign:
                    issues.append(f"{label} {key} sign: expected {exp['sign']}({exp_sign}), got idx {got[0]}")
                    vd_ok = False
                if dlon > TOL:
                    issues.append(f"{label} {key} lon diff {dlon:.6f} > {TOL}")
                    vd_ok = False
            max_vd = max(max_vd, sample_max_vd)

            # VaL == V1 sanity (vectors-internal)
            va_ok = True
            if s.get("special_lagnas_varnada", {}).get("VaL") is not None:
                va = s["special_lagnas_varnada"]["VaL"]
                v1 = s["varnada_lagnas"]["V1"]
                va_ok = (va["sign"] == v1["sign"]
                         and abs(float(va["longitude_deg"]) - float(v1["longitude_deg"])) < 1e-9)

            rows.append((label, ar_ok, bh_ok, sample_max_bh, vd_ok, sample_max_vd, va_ok))
            print(f"[{label}] arudhas={'PASS' if ar_ok else 'FAIL'} "
                  f"bhava={'PASS' if bh_ok else 'FAIL'}(max {sample_max_bh:.6f} deg) "
                  f"varnada={'PASS' if vd_ok else 'FAIL'}(max {sample_max_vd:.6f} deg) VaL==V1:{va_ok}")
    finally:
        rc = harness.close()

    print(f"\nMAX bhava span diff: {max_bhava:.6f} deg (tol {TOL})")
    print(f"MAX varnada lon diff: {max_vd:.6f} deg (tol {TOL})")
    print(f"harness exit code: {rc}")
    print(f"issues: {len(issues)}")
    for i in issues[:25]:
        print("  ISSUE:", i)
    if len(issues) > 25:
        print(f"  ... and {len(issues) - 25} more")
    passed = not issues and rc == 0 and max_bhava <= TOL and max_vd <= TOL
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
