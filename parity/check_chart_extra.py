"""Independent Sphuta/Dosha/Argala parity check vs chart_extra_vectors.json.

Spawns `cargo run -q -p jyotish-sphuta --example parity_sphuta`:
  S <jd_ut> <tz> <lat> <lon> <lagna_deg> <gulika_deg_or_-1>
    -> SPH.../SKIP/DOSHA/ARG.../END   (real Swiss backend, Lahiri)

Oracle Gulika per sample is computed live via drik.gulika_longitude
(absolute = sign*30+deg) under the service lock/profile, and the harness
is run WITH that supplied Gulika (exact route). Comparisons:
  * sphuta longitudes vs vectors (goal <= 0.01 deg), per-name max diffs
  * dosha fields exact vs vectors doshas block
  * argala vs BOTH the vectors' service-rendered argala AND direct engine
    house.get_argala(slash-joined house list) values (adjudication)
  * internal-Gulika route (Delhi only, gulika=-1): tri/deha/prana-family
    sphutas vs vectors (goal <= 0.1 deg)

Exit 0 iff: supplied-Gulika sphutas <=0.01 deg all samples, doshas exact,
argala matches ENGINE-direct exactly, internal Delhi gulika sphutas
<=0.1 deg. (Service-rendered argala divergence is reported, not gated.)
"""
import json
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
EPHE_DIR = os.environ.get("EPHE_DIR", os.path.join(os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space")), "jhora", "data", "ephe"))
VECTORS = ROOT / "parity" / "chart_extra_vectors.json"
ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
SIGNS = ["Ar", "Ta", "Ge", "Cn", "Le", "Vi", "Li", "Sc", "Sg", "Cp", "Aq", "Pi"]
PLANETS = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]
SPHUTA_NAMES = ["tri", "chatur", "pancha", "prana", "deha", "mrityu", "sookshma_tri",
                "beeja", "kshetra", "tithi", "yoga", "rahu_tithi", "yogi", "avayogi"]
GULIKA_SPHUTAS = SPHUTA_NAMES[:7]
ARG_LABELS = ["2nd", "4th", "5th", "11th"]
VIR_LABELS = ["12th", "10th", "9th", "3rd"]
TOL_SUPPLIED = 0.01
TOL_INTERNAL = 0.1


def ang_diff(a, b):
    d = abs(a - b) % 360.0
    return min(d, 360.0 - d)


class Harness:
    def __init__(self):
        env = dict(os.environ)
        env["EPHE_DIR"] = EPHE_DIR
        self.proc = subprocess.Popen(
            ["cargo", "run", "-q", "--manifest-path", "crates/jyotish-sphuta/Cargo.toml",
             "--example", "parity_sphuta"],
            cwd=str(ROOT), env=env,
            stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            text=True, bufsize=1,
        )

    def query(self, jd_ut, tz, lat, lon, lagna_deg, gulika_deg):
        q = f"S {jd_ut!r} {tz!r} {lat!r} {lon!r} {lagna_deg!r} {gulika_deg!r}"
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
            return self.proc.wait(timeout=180)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            return self.proc.wait(timeout=10)


def parse_answer(lines):
    sph, skip, dosha, arg, errs = {}, None, {}, {}, []
    for ln in lines:
        tok = ln.split()
        if not tok:
            continue
        if tok[0] == "SPH" and len(tok) == 3:
            sph[tok[1]] = float(tok[2])
        elif tok[0] == "SKIP":
            skip = tok[1] if len(tok) > 1 else ""
        elif tok[0] == "DOSHA":
            for kv in tok[1:]:
                if "=" in kv:
                    k, v = kv.split("=", 1)
                    dosha[k] = v
        elif tok[0] == "ARG" and len(tok) == 5:
            # ARG <house> <sign> A:<s1|s2|s3|s4> V:<s1|s2|s3|s4>
            house = int(tok[1])
            a_part = tok[3][2:] if tok[3].startswith("A:") else ""
            v_part = tok[4][2:] if tok[4].startswith("V:") else ""
            arg[house] = {
                "sign": tok[2],
                "argala": dict(zip(ARG_LABELS, [s.split(",") if s else [] for s in a_part.split("|")])),
                "virodhargala": dict(zip(VIR_LABELS, [s.split(",") if s else [] for s in v_part.split("|")])),
            }
        elif tok[0] == "ERR":
            errs.append(ln)
        else:
            errs.append(f"unexpected line: {ln!r}")
    return sph, skip, dosha, arg, errs


def parse_idx_list(s):
    s = s.strip()
    if s.startswith("[") and s.endswith("]"):
        inner = s[1:-1]
        return [int(x) for x in inner.split(",")] if inner else []
    return s


def oracle_gulikas(samples, profile):
    sys.path.insert(0, ORACLE_DIR)
    try:
        import app.service as svc
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as svc): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
    try:
        from jhora.panchanga import drik
    except ImportError as _e:
        sys.exit(f"oracle import failed (from jhora.panchanga import drik): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    out = {}
    with svc.COMPUTE_LOCK:
        svc.setup_profile(profile)
        for s in samples:
            dob, tob, place, _jl, _ju, _tz = svc._birth_context(dict(s["birth"]))
            gl = drik.gulika_longitude(dob, tob, place)
            gulika = float(gl[0]) * 30.0 + float(gl[1])
            raw = float(drik.gulika_raw(dob, tob, place))
            out[s["label"]] = (gulika % 360.0, raw)
    return out


def engine_argala(samples):
    """Direct engine house.get_argala on slash-joined house lists."""
    sys.path.insert(0, ORACLE_DIR)
    try:
        from jhora import utils
    except ImportError as _e:
        sys.exit(f"oracle import failed (from jhora import utils): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")
    try:
        from jhora.horoscope.chart import house as house_mod
    except ImportError as _e:
        sys.exit(f"oracle import failed (from jhora.horoscope.chart import house as house_mod): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default PyJHora-HF-Space)")

    out = {}
    for s in samples:
        positions = s["positions"]  # [[id,[sign,deg]],...] already Python-shaped
        slash = utils.get_house_planet_list_from_planet_positions(positions)
        arg, vir = house_mod.get_argala(slash)

        def names(tok):
            return [PLANETS[int(t)] for t in str(tok).split("/") if t.strip().isdigit()]

        lagna_idx = int(s["lagna_deg"] // 30) % 12
        houses = {}
        for h in range(12):
            houses[h + 1] = {
                "sign": SIGNS[(lagna_idx + h) % 12],
                "argala": {ARG_LABELS[i]: names(arg[h][i]) for i in range(4)},
                "virodhargala": {VIR_LABELS[i]: names(vir[h][i]) for i in range(4)},
            }
        out[s["label"]] = {"slash": slash, "houses": houses}
    return out


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        data = json.load(fh)
    samples = data["samples"]
    profile = data.get("profile") or {"ayanamsa": "Lahiri", "node_type": "Mean"}

    print("Computing oracle Gulika per sample (drik.gulika_longitude) ...")
    gulikas = oracle_gulikas(samples, profile)
    for label, (g, raw) in gulikas.items():
        print(f"  {label}: gulika_longitude={g:.6f} gulika_raw={raw:.6f} "
              f"diff={abs(g - raw):.2e}")

    print("Computing engine-direct argala (house.get_argala, slash lists) ...")
    engine = engine_argala(samples)
    for label, e in engine.items():
        print(f"  {label} slash house_list={e['slash']}")

    harness = Harness()
    issues = []
    sph_max_by_name = {}
    internal_detail = []
    arg_service_mismatches = []
    arg_engine_mismatches = []
    try:
        for s in samples:
            label = s["label"]
            b = s["birth"]
            tz = float(b["timezone_offset_hours"])
            lat, lon = float(b["lat"]), float(b["lon"])
            lagna_deg = float(s["lagna_deg"])
            gulika, _raw = gulikas[label]

            sph, skip, dosha, arg, errs = parse_answer(
                harness.query(float(s["jd_ut"]), tz, lat, lon, lagna_deg, gulika))
            if errs:
                issues.append(f"{label}: harness errors {errs}")
            if skip not in (None, "-"):
                issues.append(f"{label}: supplied-gulika SKIP={skip} (expected none)")

            # --- sphutas (supplied gulika) ---
            sample_max = 0.0
            for name, exp in s["sphutas"].items():
                if name not in sph:
                    issues.append(f"{label} sphuta {name}: MISSING in Rust (skip={skip})")
                    continue
                d = ang_diff(sph[name], float(exp["longitude_deg"]))
                exp_sign, _sd = exp["sign"], float(exp["sign_degree"])
                got_sign = SIGNS[int((sph[name] % 360.0) // 30) % 12]
                sph_max_by_name[name] = max(sph_max_by_name.get(name, 0.0), d)
                sample_max = max(sample_max, d)
                if d > TOL_SUPPLIED:
                    issues.append(f"{label} sphuta {name}: diff {d:.6f} deg > {TOL_SUPPLIED} "
                                  f"(exp {exp['longitude_deg']}, got {sph[name]:.6f})")
                if got_sign != exp_sign:
                    issues.append(f"{label} sphuta {name}: sign expected {exp_sign}, got {got_sign}")
            extra = [n for n in sph if n not in s["sphutas"]]
            if extra:
                issues.append(f"{label}: extra sphutas {extra}")

            # --- doshas exact ---
            expd = s["doshas"]["doshas"]
            def bstr(x):
                return "1" if x else "0"
            checks = [
                ("kala_sarpa", bstr(expd["kala_sarpa"]), dosha.get("kala_sarpa")),
                ("manglik present", bstr(expd["manglik"][0]), (dosha.get("manglik") or ",,").split(",")[0]),
                ("manglik has_exc", bstr(expd["manglik"][1]), (dosha.get("manglik") or ",,").split(",")[1] if "," in (dosha.get("manglik") or "") else None),
                ("pitru present", bstr(expd["pitru_dosha"][0]), (dosha.get("pitru") or ",").split(",")[0]),
                ("guru_chandala present", bstr(expd["guru_chandala"][0]), (dosha.get("guru_chandala") or ",,").split(",")[0]),
                ("guru_chandala jup_strong", bstr(expd["guru_chandala"][1]), (dosha.get("guru_chandala") or ",,").split(",")[1] if "," in (dosha.get("guru_chandala") or "") else None),
                ("kalathra", bstr(expd["kalathra"]), dosha.get("kalathra")),
                ("ghata", bstr(expd["ghata"]), dosha.get("ghata")),
                ("shrapit", bstr(expd["shrapit"]), dosha.get("shrapit")),
                ("ganda_moola", bstr(expd["ganda_moola"]), dosha.get("ganda_moola")),
            ]
            for field, exp, got in checks:
                if exp != got:
                    issues.append(f"{label} dosha {field}: expected {exp}, got {got}")
            # list-valued fields
            mang_tok = dosha.get("manglik", "")
            m_idx = parse_idx_list(mang_tok[mang_tok.find("["):] if "[" in mang_tok else "")
            if m_idx != [int(x) for x in expd["manglik"][2]]:
                issues.append(f"{label} dosha manglik indices: expected {expd['manglik'][2]}, got {m_idx}")
            pit_tok = dosha.get("pitru", "")
            p_idx = parse_idx_list(pit_tok[pit_tok.find("["):] if "[" in pit_tok else "")
            if p_idx != [int(x) for x in expd["pitru_dosha"][1]]:
                issues.append(f"{label} dosha pitru indices: expected {expd['pitru_dosha'][1]}, got {p_idx}")
            exp_moon = (f"{s['doshas']['moon_nakshatra'].replace(' ', '_')}"
                        f":{s['doshas']['moon_pada']}")
            if dosha.get("moon") != exp_moon:
                issues.append(f"{label} dosha moon: expected {exp_moon}, got {dosha.get('moon')}")

            # --- argala: vs service-rendered (vectors) and engine-direct ---
            svc_houses = {h["house"]: h for h in s["argala"]["houses"]}
            eng_houses = engine[label]["houses"]
            for h in range(1, 13):
                got = arg.get(h)
                if got is None:
                    issues.append(f"{label} argala house {h}: MISSING")
                    continue
                for kind, labels in (("argala", ARG_LABELS), ("virodhargala", VIR_LABELS)):
                    for lab in labels:
                        g = got[kind].get(lab)
                        sv = svc_houses[h][kind].get(lab)
                        ev = eng_houses[h][kind].get(lab)
                        if g != sv:
                            arg_service_mismatches.append(
                                f"{label} h{h} {kind} {lab}: rust={g} service={sv} engine={ev}")
                        if g != ev:
                            arg_engine_mismatches.append(
                                f"{label} h{h} {kind} {lab}: rust={g} engine={ev} service={sv}")
            print(f"[{label}] sphuta max diff {sample_max:.6f} deg; "
                  f"dosha fields checked; argala vs engine mismatches so far: "
                  f"{len(arg_engine_mismatches)}")

        # --- internal-Gulika route, Delhi only ---
        s0 = samples[0]
        b0 = s0["birth"]
        sph_i, skip_i, _d, _a, errs_i = parse_answer(harness.query(
            float(s0["jd_ut"]), float(b0["timezone_offset_hours"]),
            float(b0["lat"]), float(b0["lon"]), float(s0["lagna_deg"]), -1.0))
        print(f"\nInternal-Gulika Delhi: SKIP={skip_i} errors={errs_i}")
        for name in GULIKA_SPHUTAS:
            exp = float(s0["sphutas"][name]["longitude_deg"])
            got = sph_i.get(name)
            if got is None:
                internal_detail.append((name, None))
                issues.append(f"internal Delhi sphuta {name}: MISSING (skip={skip_i})")
            else:
                d = ang_diff(got, exp)
                internal_detail.append((name, d))
                if d > TOL_INTERNAL:
                    issues.append(f"internal Delhi sphuta {name}: diff {d:.6f} > {TOL_INTERNAL}")
    finally:
        rc = harness.close()

    print("\n--- Supplied-Gulika sphuta max diff per name (deg) ---")
    for name in SPHUTA_NAMES:
        print(f"  {name:<14} {sph_max_by_name.get(name, float('nan')):.6f}")
    overall_sph = max(sph_max_by_name.values()) if sph_max_by_name else float("nan")
    print(f"OVERALL supplied-gulika sphuta max diff: {overall_sph:.6f} deg (tol {TOL_SUPPLIED})")

    print(f"\n--- Internal-Gulika Delhi (gulika-dependent sphutas) ---")
    for name, d in internal_detail:
        print(f"  {name:<14} {'MISSING' if d is None else f'{d:.6f} deg'}")
    internal_max = max((d for _, d in internal_detail if d is not None), default=float("nan"))
    print(f"OVERALL internal Delhi max diff: {internal_max:.6f} deg (tol {TOL_INTERNAL})")

    print(f"\n--- Argala adjudication ---")
    print(f"Rust vs SERVICE-rendered mismatching slots: {len(arg_service_mismatches)}")
    for m in arg_service_mismatches[:20]:
        print("  SVC-DIFF:", m)
    if len(arg_service_mismatches) > 20:
        print(f"  ... and {len(arg_service_mismatches) - 20} more")
    print(f"Rust vs ENGINE-direct mismatching slots: {len(arg_engine_mismatches)}")
    for m in arg_engine_mismatches[:20]:
        print("  ENG-DIFF:", m)
    # Delhi house-1 spotlight
    print("Delhi house1 spotlight (argala 11th / virodha 10th):")
    d0svc = {h["house"]: h for h in samples[0]["argala"]["houses"]}[1]
    print(f"  service: 11th={d0svc['argala'].get('11th')} 10th(vir)={d0svc['virodhargala'].get('10th')}")
    e0 = engine["Delhi-1990"]["houses"][1]
    print(f"  engine:  11th={e0['argala'].get('11th')} 10th(vir)={e0['virodhargala'].get('10th')}")

    print(f"\nharness exit code: {rc}")
    print(f"issues (sphuta/dosha/gulika-internal): {len(issues)}")
    for i in issues[:20]:
        print("  ISSUE:", i)
    if len(issues) > 20:
        print(f"  ... and {len(issues) - 20} more")
    passed = (not issues and not arg_engine_mismatches and rc == 0)
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
