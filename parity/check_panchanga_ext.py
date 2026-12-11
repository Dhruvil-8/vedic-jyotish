"""Independent VERIFIER-2 parity check: jyotish-panchanga extended limbs.

Rust side: spawns crates/jyotish-panchanga/examples/parity_panchanga_ext.rs
  cargo run -q -p jyotish-panchanga --example parity_panchanga_ext
stdin: `X <jd_ut> <tz> <lat> <lon>`; stdout block ending in END.

Oracle side (live, read-only): app.service.panchanga_at / muhurta_at from
D:\\Astrology\\PyJHora-HF-Space for the Delhi/Mumbai/Sydney samples of
parity/panchanga_vectors.json at their birth datetimes (jd_ut from vectors).

Gated tolerances:
  moonrise/moonset <= 600 s (seconds-of-day, circular)
  lunar_month index/adhika/nija exact
  kaala_windows endpoints <= 2 s
  durmuhurtam endpoints <= 2 s (flat oracle strings vs Rust pairs)
  shubha_hora planet sequence (24) exact; first window endpoints <= 2 s
  abhijit endpoints <= 2 s
  amrit_kaalam count (service.muhurta_at) exact
  samvatsara: oracle service error recorded (expected present); Rust Delhi
    Jan-1990 index == 2 and post-Mesha 1990-04-15 index == 3 (algorithm read)
  Phalguna quirk: oracle drik.lunar_month(1990-03-01, Delhi) index == 0 and
    Rust index == 0 with name Phalguna, flags exact
Exit 0 iff no gated exceedance / parse / comm error.
Run with the Python 3.11 interpreter on this machine (has pyswisseph;
the default Python 3.13 here does not):
  C:\\Users\\admin\\AppData\\Local\\Programs\\Python\\Python311\\python.exe parity/check_panchanga_ext.py
"""
import os
import contextlib
import io
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(os.environ.get("PYJHORA_RUST_DIR", r"D:\Astrology\pyjhora-rust"))
ORACLE_ROOT = os.environ.get("PYJHORA_DIR", r"D:\Astrology\PyJHora-HF-Space")
VECTORS = ROOT / "parity" / "panchanga_vectors.json"
LABELS = ["Delhi-1990", "Mumbai-2000", "Sydney-2025"]

TOL_MOON = 600.0
TOL_SEC = 2.0


def to_sec(x):
    """Oracle time value -> seconds of day. Accepts 'HH:MM:SS' (+ optional
    AM/PM), or numeric hours."""
    if isinstance(x, (int, float)) and not isinstance(x, bool):
        return float(x) * 3600.0
    s = str(x).strip()
    # utils.to_dms appends a day-offset suffix e.g. "00:11:22 (+1)" for
    # times past midnight; seconds-of-day (mod 86400) is unaffected.
    if "(" in s:
        s = s[: s.index("(")].strip()
    ampm = ""
    if s.upper().endswith("AM") or s.upper().endswith("PM"):
        ampm = s[-2:].upper()
        s = s[:-2].strip()
    parts = s.split(":")
    h = float(parts[0]); m = float(parts[1]) if len(parts) > 1 else 0.0
    sec = float(parts[2]) if len(parts) > 2 else 0.0
    if ampm == "AM":
        h = h % 12
    elif ampm == "PM":
        h = h % 12 + 12
    return h * 3600.0 + m * 60.0 + sec


def circ_diff(a, b):
    d = abs(a - b) % 86400.0
    return min(d, 86400.0 - d)


def local_sec(jd_ut, tz):
    return ((jd_ut + tz / 24.0 + 0.5) % 1.0) * 86400.0


def main():
    with open(VECTORS, encoding="utf-8") as fh:
        all_samples = {s["label"]: s for s in json.load(fh)["samples"]}
    samples = [all_samples[l] for l in LABELS]

    sys.path.insert(0, ORACLE_ROOT)
    try:
        import app.service as service  # noqa: E402  (live oracle, read-only)
    except ImportError as _e:
        sys.exit(f"oracle import failed (import app.service as service): {_e} — run with py -3.11 (pyswisseph installed) and set PYJHORA_DIR to the PyJHora checkout (default D:\\Astrology\\PyJHora-HF-Space)")

    proc = subprocess.Popen(
        ["cargo", "run", "-q", "-p", "jyotish-panchanga",
         "--example", "parity_panchanga_ext"],
        cwd=str(ROOT), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
        text=True, bufsize=1,
    )

    def query(q):
        lines = []
        try:
            proc.stdin.write(q + "\n"); proc.stdin.flush()
            while True:
                ans = proc.stdout.readline()
                if not ans:
                    lines.append("EOF-NO-ANSWER"); break
                lines.append(ans.strip())
                if ans.strip() == "END":
                    break
        except (BrokenPipeError, OSError) as exc:
            lines.append(f"COMM-ERROR {exc}")
        return lines

    def rust_block(jd_ut, tz, lat, lon):
        blk = {}
        for ln in query(f"X {jd_ut!r} {tz!r} {lat!r} {lon!r}"):
            t = ln.split()
            if not t or t[0] == "END":
                continue
            blk[t[0]] = t[1:]
        return blk

    maxima = {}
    exceed = []
    errors = []
    notes = []

    def upd(key, diff, where):
        cur = maxima.get(key)
        if cur is None or diff > cur[0]:
            maxima[key] = (diff, where)

    def gate_time(key, got_sec, exp_sec, tol, where):
        d = circ_diff(got_sec, exp_sec)
        upd(key, d, where)
        if d > tol:
            exceed.append(f"{where}: diff {d:.2f}s > {tol}s (rust_sec={got_sec:.2f} oracle_sec={exp_sec:.2f})")
        return d

    try:
        for s in samples:
            label = s["label"]
            b = s["birth"]
            jd_ut = float(s["jd_ut"])
            tz = float(b["timezone_offset_hours"]); lat = float(b["lat"]); lon = float(b["lon"])
            blk = rust_block(jd_ut, tz, lat, lon)
            if any(k.startswith("ERR") for k in blk) or "MOONRISE" not in blk:
                errors.append(f"{label}: rust harness failed: {blk}")
                continue
            with contextlib.redirect_stdout(io.StringIO()):
                out = service.panchanga_at(b["date"], b["time"], lat, lon, tz, b.get("city", "Custom"))
                mout = service.muhurta_at(b["date"], b["time"], lat, lon, tz, b.get("city", "Custom"))

            # moonrise / moonset (<=600s)
            for key_rust, key_oracle in (("MOONRISE", "moonrise"), ("MOONSET", "moonset")):
                if key_oracle in out:
                    got = local_sec(float(blk[key_rust][0]), tz)
                    gate_time(key_oracle, got, to_sec(out[key_oracle]), TOL_MOON, f"{label} {key_oracle}")
                else:
                    errors.append(f"{label}: oracle missing {key_oracle} (err={out.get(key_oracle + '_error')})")

            # lunar_month exact
            rt = blk.get("LUNAR", [])
            olm = out.get("lunar_month")
            if olm is not None and len(rt) >= 3:
                r_idx, r_adh, r_nija = int(rt[0]), int(rt[1]), int(rt[2])
                o_idx, o_adh, o_nija = int(olm["index"]), int(olm["adhika_maasa"]), int(olm["nija_maasa"])
                upd("lunar_index_absdiff", abs(r_idx - o_idx), label)
                tag = "PASS" if (r_idx, r_adh, r_nija) == (o_idx, int(o_adh), int(o_nija)) else "FAIL"
                print(f"[{label}] LUNAR {tag} rust=({r_idx},{r_adh},{r_nija}) oracle=({o_idx},{o_adh},{o_nija})")
                if tag == "FAIL":
                    exceed.append(f"{label} lunar_month: rust {(r_idx, r_adh, r_nija)} != oracle {(o_idx, o_adh, o_nija)}")
            else:
                errors.append(f"{label}: lunar missing rust={rt} oracle={olm} err={out.get('lunar_month_error')}")

            # samvatsara oracle error (expected); rust values reported
            if "samvatsara_error" in out:
                notes.append(f"{label}: oracle samvatsara_error = {out['samvatsara_error']!r}")
            elif "samvatsara" in out:
                notes.append(f"{label}: oracle samvatsara (no error) = {out['samvatsara']!r}")
            else:
                notes.append(f"{label}: oracle samvatsara limb absent")
            print(f"[{label}] SAMV rust={blk.get('SAMV')} oracle_error={out.get('samvatsara_error')}")

            # kaala windows <=2s
            rk = blk.get("KAALA", [])
            ok = out.get("kaala_windows") or {}
            for i, (oname, rname) in enumerate([("rahu_kaalam", "rahu"), ("yamagandam", "yamagandam"), ("gulikai", "gulikai")]):
                oval = ok.get(oname)
                if oval is None or len(rk) < 6:
                    errors.append(f"{label}: kaala {oname} missing rust={rk} oracle={oval}"); continue
                for j, suf in enumerate(("start", "end")):
                    gate_time(f"kaala.{oname}.{suf}", to_sec(rk[2 * i + j]), to_sec(oval[j]), TOL_SEC,
                              f"{label} kaala {oname} {suf}")

            # durmuhurtam <=2s, flat oracle strings
            od = out.get("durmuhurtam") or []
            rd_pairs = [p.strip() for p in blk.get("DURM", [""])[0].split(";") if p.strip()]
            r_flat = []
            for p in rd_pairs:
                r_flat.extend(p.split("-"))
            if len(r_flat) != len(od):
                exceed.append(f"{label} durmuhurtam count: rust {len(r_flat)} endpoints vs oracle {len(od)}")
            for j, (g, e) in enumerate(zip(r_flat, od)):
                gate_time("durmuhurtam", to_sec(g), to_sec(e), TOL_SEC, f"{label} durm[{j}]")

            # shubha_hora: 24 names exact + first window <=2s
            o_hora = out.get("shubha_hora") or []
            planets = getattr(service, "PLANETS", None) or \
                ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]
            o_names = []
            for w in o_hora:
                if isinstance(w, dict):
                    o_names.append(str(w.get("planet")))
                else:
                    o_names.append(str(planets[int(w[0])]) if planets else str(w[0]))
            r_names = blk.get("SHUBHA", [""])[0].split(",") if blk.get("SHUBHA") else []
            if r_names != o_names:
                exceed.append(f"{label} shubha_hora names differ:\n  rust={r_names}\n  oracle={o_names}")
            notes.append(f"{label}: shubha names rust==oracle: {r_names == o_names} (n={len(r_names)}/{len(o_names)})")
            if o_hora and len(blk.get("SHUBHA", [])) >= 3:
                w0 = o_hora[0]
                os_, oe_ = (w0.get("start"), w0.get("end")) if isinstance(w0, dict) else (w0[1], w0[2])
                gate_time("shubha_first_start", to_sec(blk["SHUBHA"][1]), to_sec(os_), TOL_SEC, f"{label} shubha[0] start")
                gate_time("shubha_first_end", to_sec(blk["SHUBHA"][2]), to_sec(oe_), TOL_SEC, f"{label} shubha[0] end")

            # abhijit <=2s
            oa = out.get("abhijit_muhurta") or []
            ra = blk.get("ABHIJIT", [])
            if len(oa) == 2 and len(ra) == 2:
                gate_time("abhijit_start", to_sec(ra[0]), to_sec(oa[0]), TOL_SEC, f"{label} abhijit start")
                gate_time("abhijit_end", to_sec(ra[1]), to_sec(oa[1]), TOL_SEC, f"{label} abhijit end")
            else:
                errors.append(f"{label}: abhijit missing rust={ra} oracle={oa} err={out.get('abhijit_error')}")

            # amrit count exact via muhurta_at
            o_amrit = mout.get("amrit_kaalam")
            r_amrit = blk.get("AMRITCOUNT", [None])[0]
            if o_amrit is None:
                errors.append(f"{label}: oracle amrit_kaalam missing err={mout.get('amrit_kaalam_error')}")
            else:
                upd("amrit_count_absdiff", abs(int(r_amrit) - len(o_amrit)), label)
                print(f"[{label}] AMRITCOUNT rust={r_amrit} oracle={len(o_amrit)}")
                if int(r_amrit) != len(o_amrit):
                    exceed.append(f"{label} amrit count: rust {r_amrit} != oracle {len(o_amrit)}")

            # Delhi samvatsara algorithm expectation: Jan-1990 pre-Mesha -> 2
            if label == "Delhi-1990":
                sv = blk.get("SAMV", [])
                if not (sv and int(sv[0]) == 2):
                    exceed.append(f"Delhi samvatsara: rust {sv} != expected index 2 (pre-Mesha 1989 -> (1989-1-1926)%60=2)")

        # --- Phalguna quirk: 1990-03-01 12:00 Delhi local ---
        jd_local_mar1 = 2447952.0  # 1990-03-01 12:00 local (Delhi Jan1 12:34 jd 2447893.023611 +59d -34m)
        tz_d = 5.5
        blk_p = rust_block(jd_local_mar1 - tz_d / 24.0, tz_d, 28.6139, 77.209)
        # oracle: direct drik.lunar_month on local JD (service-internal convention)
        oracle_lm = None
        method = "drik.lunar_month direct"
        try:
            with contextlib.redirect_stdout(io.StringIO()):
                with service.COMPUTE_LOCK:
                    service.setup_profile({"ayanamsa": "Lahiri", "node_type": "Mean"})
                    place = service.drik.Place("Delhi", 28.6139, 77.209, tz_d)
                    jd_o = service.utils.julian_day_number(service.drik.Date(1990, 3, 1), (12, 0, 0))
                    lm_raw = service.drik.lunar_month(jd_o, place)
            oracle_lm = (int(lm_raw[0]), int(bool(lm_raw[1])), int(bool(lm_raw[2])))
            notes.append(f"Phalguna oracle jd_local={jd_o} raw={list(lm_raw)}")
        except Exception as exc:  # fallback via service limb (same drik call internally)
            method = f"service.panchanga_at fallback (direct failed: {exc!r})"
            with contextlib.redirect_stdout(io.StringIO()):
                o2 = service.panchanga_at("01/03/1990", "12:00:00", 28.6139, 77.209, tz_d, "Delhi")
            olm2 = o2.get("lunar_month")
            if olm2:
                oracle_lm = (int(olm2["index"]), int(olm2["adhika_maasa"]), int(olm2["nija_maasa"]))
            notes.append(f"Phalguna oracle via {method}: {olm2} err={o2.get('lunar_month_error')}")
        rt = blk_p.get("LUNAR", [])
        print(f"[Phalguna-1990-03-01] oracle({method})={oracle_lm} rust LUNAR={rt}")
        if oracle_lm is None:
            errors.append("Phalguna: oracle lunar_month unavailable")
        elif oracle_lm[0] != 0:
            exceed.append(f"Phalguna: oracle index {oracle_lm[0]} != expected quirk 0")
        if len(rt) >= 4:
            if int(rt[0]) != 0:
                exceed.append(f"Phalguna: rust index {rt[0]} != 0")
            if rt[3] != "Phalguna":
                exceed.append(f"Phalguna: rust name {rt[3]!r} != 'Phalguna'")
            if oracle_lm is not None and (int(rt[0]), int(rt[1]), int(rt[2])) != oracle_lm:
                exceed.append(f"Phalguna flags: rust {(rt[0], rt[1], rt[2])} != oracle {oracle_lm}")
        else:
            errors.append(f"Phalguna: rust LUNAR malformed {rt}")

        # --- Samvatsara post-Mesha: 1990-04-15 12:00 Delhi local -> index 3 ---
        jd_local_apr15 = 2447997.0  # 1990-04-15 12:00 local
        blk_s = rust_block(jd_local_apr15 - tz_d / 24.0, tz_d, 28.6139, 77.209)
        print(f"[Samvatsara-1990-04-15 post-Mesha] rust SAMV={blk_s.get('SAMV')}")
        sv = blk_s.get("SAMV", [])
        if not (sv and int(sv[0]) == 3):
            exceed.append(f"Post-Mesha samvatsara: rust {sv} != expected index 3 ((1990-1-1926)%60=3)")
        elif len(sv) > 1 and sv[1] != "Pramoda":
            exceed.append(f"Post-Mesha samvatsara name: rust {sv[1]!r} != 'Pramoda' (index 3)")
    finally:
        try:
            if proc.stdin and not proc.stdin.closed:
                proc.stdin.close()
        except OSError:
            pass
        try:
            rc = proc.wait(timeout=120)
        except subprocess.TimeoutExpired:
            proc.kill(); rc = proc.wait(timeout=10)

    print()
    print("=== Per-field max |diff| (seconds unless noted) ===")
    for k in sorted(maxima):
        d, w = maxima[k]
        print(f"  {k:<28} max={d:.3f}  worst={w}")
    print("notes:")
    for n in notes:
        print("  NOTE:", n)
    print(f"harness exit code: {rc}")
    print(f"errors ({len(errors)}):")
    for e in errors:
        print("  ERR:", e)
    print(f"exceedances ({len(exceed)}):")
    for e in exceed:
        print("  OVER:", e)
    passed = not errors and not exceed and rc == 0
    print("RESULT:", "PASS" if passed else "FAIL")
    return 0 if passed else 1


if __name__ == "__main__":
    sys.exit(main())
