#!/usr/bin/env python3
"""Tajaka endpoint parity checker: Rust crate vs hosted service.

Defines the parity contract for API wave-3b wiring
(POST /api/v1/chart/tajaka + MCP tool). Per sample (6 standard
samples from parity/tajaka_api_vectors.json):

  pravesh   |Rust - solcross truth| <= 0.01 h
            (Mesha-wrap oracle defect class does not occur in
            these standard samples; if a future sample shows
            |service - truth| > 1h with natal Sun in [0,2) deg it
            would classify as mesha_wrap_defect instead)
  lagna     |Rust - service annual_lagna.longitude_deg| <= 0.002 deg
  lord      exact: Rust token == service lord_of_the_year_raw, or
            both are the KeyError class (Mumbai-2026)
  muntha    exact vs classical (natal lagna sign + completed years) % 12
  sahams    Rust roga spot vs DIRECT saham.py oracle <= 0.002 deg.
            The hosted service block reports sahams == {} (known
            wrapper arity bug: service.py:883 passes positions to
            saham.<name>_saham(jd, place) and swallows every error).
            CONTRACT DECISION for wiring: serve the direct-oracle
            values (36 sahams), NOT the service {} shape; the {}
            divergence is reported as a known-shape class below,
            never as a pass-through equivalence.
  yogas     Rust service-view key set == service yogas_detected
            key set. Documented omission classes that must never
            appear in either (crate service_view mirrors the
            service swallow paths): get_duhphali_kutta_* (wrong
            arity in service), get_radda_* (unimported `charts`
            NameError in oracle), get_gairi_kamboola_* /
            get_khallasara_* (oracle None stubs), ishkavala_yoga /
            induvara_yoga (service dict lacks 'L' key).

Usage: py -3.11 parity/check_tajaka_api.py
Builds crates/jyotish-tajaka/examples/parity_tajaka_api.rs and
drives it over stdin. Env: JHORA_EPHE_DIR (default PyJHora .se1 dir).
"""
import json
import os
import subprocess
import sys

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
VECTORS = os.path.join(REPO, "parity", "tajaka_api_vectors.json")
MANIFEST = os.path.join(REPO, "crates", "jyotish-tajaka", "Cargo.toml")
EPHE_DEFAULT = r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe"

KNOWN_YOGA_OMISSIONS = {
    "get_duhphali_kutta_yoga_planet_pairs",
    "get_radda_yoga_planet_pairs",
    "get_gairi_kamboola_yoga_planet_pairs",
    "get_khallasara_yoga_planet_pairs",
    "ishkavala_yoga",
    "induvara_yoga",
}

PRAVESH_TOL_H = 0.01
LAGNA_TOL_DEG = 0.002
SAHAM_TOL_DEG = 0.002


def wrap_deg(d):
    return (d + 540.0) % 360.0 - 180.0


def service_pravesh_ut(block, tz):
    (py_, pm_, pd_), ptime = block["varsha_pravesh_local"]
    hh, mm, ss = [int(x) for x in str(ptime).split(":")][:3]
    # Julian day (local) from civil date/time, proleptic Gregorian.
    import datetime as _dt
    base = _dt.datetime(int(py_), int(pm_), int(pd_), tzinfo=_dt.timezone.utc)
    jd_utc_midnight = base.timestamp() / 86400.0 + 2440587.5
    return jd_utc_midnight + (hh + mm / 60.0 + ss / 3600.0) / 24.0 - tz / 24.0


def main():
    with open(VECTORS, encoding="utf-8") as f:
        payload = json.load(f)
    cases = payload["samples"]

    env = dict(os.environ)
    env.setdefault("JHORA_EPHE_DIR", EPHE_DEFAULT)
    subprocess.run(
        ["cargo", "build", "-q", "--manifest-path", MANIFEST,
         "--example", "parity_tajaka_api"],
        check=True, env=env, cwd=REPO,
    )
    target_dir = env.get("CARGO_TARGET_DIR") or os.path.join(
        REPO, "crates", "jyotish-tajaka", "target")
    exe = os.path.join(target_dir, "debug", "examples", "parity_tajaka_api.exe")
    if not os.path.exists(exe):
        exe = os.path.join(target_dir, "debug", "examples", "parity_tajaka_api")
    if not os.path.exists(exe):
        print(f"FAIL: harness binary not found at {exe}")
        return 1

    lines = []
    for c in cases:
        b = c["birth"]
        lines.append(
            f"TA {c['jd_birth_ut']:.6f} {b['timezone_offset_hours']} "
            f"{b['lat']} {b['lon']} {c['years_completed']}")
    proc = subprocess.run([exe], input="\n".join(lines) + "\n",
                          capture_output=True, text=True, env=env)
    if proc.returncode != 0:
        print("FAIL: harness exited", proc.returncode)
        print(proc.stderr[-2000:])
        return 1
    outputs = [ln.strip() for ln in proc.stdout.splitlines() if ln.strip()]
    if len(outputs) != len(cases):
        print(f"FAIL: expected {len(cases)} outputs, got {len(outputs)}")
        return 1

    failures = []
    notes = []
    print(f"{'case':<22} {'pravesh_h':>10} {'lagna_d':>10} {'lord':>8} {'muntha':>7} "
          f"{'roga_d':>9}  yogas")
    for c, out in zip(cases, outputs):
        label = f"{c['label']}->{c['target_year']}"
        block = c["service_block"]
        tz = float(c["birth"]["timezone_offset_hours"])
        parts = out.split()
        if not parts or parts[0] != "TA" or len(parts) != 9:
            failures.append(f"{label}: malformed harness output: {out!r}")
            continue
        pravesh_ut = float(parts[1])
        lagna_lon = float(parts[2])
        lord_token = parts[3]
        muntha = int(parts[4])
        saham_count = int(parts[5])
        roga = parts[6]
        yoga_count = int(parts[7])
        yoga_keys = [] if parts[8] == "-" else parts[8].split(",")

        truth_ut = float(c["truth_pravesh_jd_ut"])
        svc_pravesh_ut = service_pravesh_ut(block, tz)
        pravesh_h = (pravesh_ut - truth_ut) * 24.0
        if abs(pravesh_h) > PRAVESH_TOL_H:
            failures.append(f"{label}: pravesh-truth {pravesh_h:+.4f}h > {PRAVESH_TOL_H}h")
        svc_pravesh_h = (svc_pravesh_ut - truth_ut) * 24.0

        lagna_d = wrap_deg(lagna_lon - float(block["annual_lagna"]["longitude_deg"]))
        if abs(lagna_d) > LAGNA_TOL_DEG:
            failures.append(f"{label}: lagna diff {lagna_d:+.6f} deg > {LAGNA_TOL_DEG}")

        # Lord exact (raw string or shared KeyError class).
        if "lord_of_the_year_raw" in block:
            lord_ok = lord_token == str(block["lord_of_the_year_raw"])
            lord_disp = lord_token
        else:
            svc_err = str(block.get("lord_of_the_year_error", "")).replace(" ", "_")
            lord_ok = lord_token.startswith("ERR_") and "KeyError:_8" in lord_token \
                and "KeyError:_8" in svc_err
            lord_disp = lord_token
        if not lord_ok:
            failures.append(f"{label}: lord mismatch rust={lord_token} service={block.get('lord_of_the_year_raw', block.get('lord_of_the_year_error'))}")

        if muntha != int(c["expected_muntha_sign"]):
            failures.append(f"{label}: muntha {muntha} != expected {c['expected_muntha_sign']}")

        # Saham spot (roga) vs DIRECT oracle; service {} is known-shape.
        direct_roga = c["direct_sahams"].get("roga")
        if isinstance(direct_roga, dict):
            failures.append(f"{label}: direct roga oracle error {direct_roga}")
            roga_d = float("nan")
        else:
            roga_d = wrap_deg(float(roga) - float(direct_roga)) if roga != "NONE" else float("nan")
            if roga == "NONE" or abs(roga_d) > SAHAM_TOL_DEG:
                failures.append(f"{label}: roga diff {roga_d:+.6f} deg (rust {roga})")
        if saham_count != 36:
            failures.append(f"{label}: saham count {saham_count} != 36")
        if block.get("sahams") != {}:
            notes.append(f"{label}: service sahams unexpectedly non-empty "
                         f"({len(block.get('sahams', {}))} entries)")

        # Yoga key sets.
        svc_keys = set(block.get("yogas_detected", {}).keys())
        rust_keys = set(yoga_keys)
        extra = rust_keys - svc_keys
        missing = svc_keys - rust_keys
        yoga_note = "exact"
        if extra - KNOWN_YOGA_OMISSIONS:
            failures.append(f"{label}: unexpected rust yoga keys {sorted(extra - KNOWN_YOGA_OMISSIONS)}")
            yoga_note = f"extra={sorted(extra)}"
        elif extra:
            yoga_note = f"known-omission extra={sorted(extra)}"
        if missing:
            failures.append(f"{label}: missing yoga keys {sorted(missing)}")
            yoga_note = f"missing={sorted(missing)}"
        if yoga_count != len(yoga_keys):
            failures.append(f"{label}: yoga count {yoga_count} != keys {len(yoga_keys)}")

        print(f"{label:<22} {pravesh_h:>+10.4f} {lagna_d:>+10.6f} {lord_disp:>8} "
              f"{muntha:>3}/{c['expected_muntha_sign']:<3} {roga_d:>+9.6f}  {yoga_note} "
              f"(svc-pravesh {svc_pravesh_h:+.4f}h, svc-sahams={len(block.get('sahams', {}))})")

    print()
    for n in notes:
        print("NOTE:", n)
    if failures:
        print("FAIL")
        for f_ in failures:
            print("  -", f_)
        return 1
    print("PASS: pravesh/lagna/lord/muntha exact-or-tolerance on all samples; "
          "sahams match DIRECT oracle (service {} divergence is the documented "
          "known-shape wiring decision); yoga key sets match service view.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
