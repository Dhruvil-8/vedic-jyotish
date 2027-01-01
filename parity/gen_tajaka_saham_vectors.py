#!/usr/bin/env python3
"""Generate direct saham.py oracle vectors for the 6 tajaka samples.

Reads parity/tajaka_vectors.json (service samples: births, places,
varsha-pravesh local times), then calls jhora.horoscope.transit.saham
DIRECTLY (saham.<name>_saham(jd_local, place)) — bypassing the hosted
service wrapper, whose per-saham loop passes positions where the
saham.py functions expect (jd, place) and therefore always fails
(sahams == {} in the service vectors).

Outputs:
  parity/tajaka_saham_vectors.json           (external checkers)
  crates/jyotish-tajaka/tests/saham_vectors.rs  (hermetic Rust test data)

Run with:  py -3.11 parity/gen_tajaka_saham_vectors.py
Env:       PYJHORA_DIR (default PyJHora-HF-Space)

Profile mirrors app.service.setup_profile for Lahiri/Mean.
"""
import json
import os
import sys

PYJHORA_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
sys.path.insert(0, PYJHORA_DIR)

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC_VECTORS = os.path.join(REPO, "parity", "tajaka_vectors.json")
OUT_JSON = os.path.join(REPO, "parity", "tajaka_saham_vectors.json")
OUT_RS = os.path.join(REPO, "crates", "jyotish-tajaka", "tests", "saham_vectors.rs")

PLANET_NAMES = ["Sun", "Moon", "Mars", "Mercury", "Jupiter", "Venus", "Saturn", "Rahu", "Ketu"]


def main():
    import swisseph as swe
    from jhora import const, utils
    from jhora.panchanga import drik
    from jhora.horoscope.transit import saham as saham_mod

    ephe_dir = os.path.join(PYJHORA_DIR, "jhora", "data", "ephe")
    if os.path.isdir(ephe_dir):
        swe.set_ephe_path(ephe_dir)
    # Lahiri / Mean-node profile (service setup_profile equivalent).
    drik.set_ayanamsa_mode("LAHIRI")
    const._use_true_nodes_for_rahu_ketu = False
    try:
        drik.set_planet_list(set_rahu_ketu_as_true_nodes=False)
    except Exception:
        pass

    planet_ids = [
        const._SUN, const._MOON, const._MARS, const._MERCURY,
        const._JUPITER, const._VENUS, const._SATURN, const._RAHU, const._KETU,
    ]

    with open(SRC_VECTORS, encoding="utf-8") as f:
        src = json.load(f)

    out_samples = []
    max_lagna_diff = 0.0
    for s in src["samples"]:
        birth = s["birth"]
        tz = float(birth["timezone_offset_hours"])
        place = drik.Place(
            birth.get("city") or "Custom",
            float(birth["lat"]), float(birth["lon"]), tz,
        )
        (py_, pm_, pd_), ptime = s["varsha_pravesh_local"]
        ph, pmi, ps = [int(x) for x in str(ptime).split(":")][:3]
        jd_local = utils.julian_day_number(
            drik.Date(int(py_), int(pm_), int(pd_)), (ph, pmi, ps))
        jd_ut = jd_local - tz / 24.0

        asc = drik.ascendant(jd_local, place)
        lagna_lon = (int(asc[0]) * 30 + float(asc[1])) % 360
        recorded_lagna = float(s["annual_lagna"]["longitude_deg"])
        lagna_diff = abs((lagna_lon - recorded_lagna + 540) % 360 - 180)
        max_lagna_diff = max(max_lagna_diff, lagna_diff)

        planets = {}
        for name, pid in zip(PLANET_NAMES, planet_ids):
            planets[name] = round(float(drik.sidereal_longitude(jd_ut, pid)) % 360, 6)
        # Mean node directly (service _node_longitude with node_type=Mean);
        # drik.sidereal_longitude for Rahu honours the true-node setting
        # in this build regardless of set_planet_list(False).
        node_flags = swe.FLG_SWIEPH | swe.FLG_SIDEREAL | swe.FLG_SPEED
        rahu_mean = float(swe.calc_ut(jd_ut, swe.MEAN_NODE, node_flags)[0][0]) % 360
        planets["Rahu"] = round(rahu_mean, 6)
        planets["Ketu"] = round((rahu_mean + 180.0) % 360, 6)

        night = bool(saham_mod.is_night_time_birth(jd_local, place))

        sahams = {}
        for sah_name in const._saham_list:
            fn = getattr(saham_mod, f"{sah_name}_saham", None)
            if fn is None:
                sahams[sah_name] = {"error": "AttributeError: no such saham function"}
                continue
            try:
                val = float(fn(jd_local, place))
                sahams[sah_name] = round(val % 360, 6)
            except Exception as e:  # record oracle failure per saham
                sahams[sah_name] = {"error": f"{type(e).__name__}: {e}"}

        out_samples.append({
            "label": s["label"],
            "target_year": s["target_year"],
            "birth": birth,
            "pravesh_jd_local": jd_local,
            "pravesh_jd_ut": jd_ut,
            "annual_lagna_longitude_deg": round(lagna_lon, 6),
            "recorded_service_lagna_deg": recorded_lagna,
            "lagna_diff_vs_service_deg": round(lagna_diff, 6),
            "night_time_at_pravesh": night,
            "planet_longitudes_deg": planets,
            "sahams": sahams,
        })

    payload = {
        "generated_by": "gen_tajaka_saham_vectors.py",
        "oracle": "PyJHora jhora/horoscope/transit/saham.py direct calls (Lahiri/Mean), "
                  "bypassing app.service wrapper (whose sahams are always {})",
        "saham_list": list(const._saham_list),
        "samples": out_samples,
    }
    with open(OUT_JSON, "w", encoding="utf-8") as f:
        json.dump(payload, f, indent=2)

    write_rust_module(out_samples, list(const._saham_list))

    n_err = 0
    print("samples:", len(out_samples))
    print(f"max lagna diff fresh-oracle vs service-recorded: {max_lagna_diff:.6f} deg "
          "(crate lagna vs these values is asserted <=0.002 deg by "
          "tests::lagna_matches_oracle_on_all_six_samples and the ignored "
          "real-ephemeris test)")
    for s in out_samples:
        errs = [k for k, v in s["sahams"].items() if isinstance(v, dict)]
        n_err += len(errs)
        print(f"  {s['label']}->{s['target_year']}: lagna={s['annual_lagna_longitude_deg']:.6f} "
              f"diff={s['lagna_diff_vs_service_deg']:.6f} night={s['night_time_at_pravesh']} "
              f"saham_errors={errs if errs else 'none'}")
    print("total saham oracle errors:", n_err)
    print("wrote", OUT_JSON)
    print("wrote", OUT_RS)


def write_rust_module(samples, saham_list):
    lines = []
    lines.append("// SPDX-License-Identifier: AGPL-3.0-or-later")
    lines.append("//! GENERATED by parity/gen_tajaka_saham_vectors.py — do not edit by hand.")
    lines.append("//! Direct `saham.py` oracle values (Lahiri/Mean) for the six")
    lines.append("//! `parity/tajaka_vectors.json` samples. `None` marks a saham whose")
    lines.append("//! oracle call raised (error string recorded in the JSON vectors).")
    lines.append("")
    lines.append("/// One sample: oracle annual lagna + planet longitudes (Sun..Ketu")
    lines.append("/// engine order) at pravesh, and the 36 direct-saham oracle values")
    lines.append("/// in `const._saham_list` order.")
    lines.append("pub struct SahamSample {")
    lines.append("    pub label: &'static str,")
    lines.append("    pub night_time_at_pravesh: bool,")
    lines.append("    pub lagna_lon: f64,")
    lines.append("    pub lons: [f64; 9],")
    lines.append("    pub sahams: [(&'static str, Option<f64>); 36],")
    lines.append("}")
    lines.append("")
    lines.append("pub const SAMPLES: &[SahamSample] = &[")
    for s in samples:
        lons = s["planet_longitudes_deg"]
        lon_list = ", ".join(f"{lons[n]:.6f}" for n in PLANET_NAMES)
        lines.append("    SahamSample {")
        lines.append(f'        label: "{s["label"]}->{s["target_year"]}",')
        lines.append(f'        night_time_at_pravesh: {str(s["night_time_at_pravesh"]).lower()},')
        lines.append(f'        lagna_lon: {s["annual_lagna_longitude_deg"]:.6f},')
        lines.append(f"        lons: [{lon_list}],")
        lines.append("        sahams: [")
        for name in saham_list:
            v = s["sahams"][name]
            if isinstance(v, dict):
                lines.append(f'            ("{name}", None), // oracle error: {v["error"]}')
            else:
                lines.append(f'            ("{name}", Some({v:.6f})),')
        lines.append("        ],")
        lines.append("    },")
    lines.append("];")
    lines.append("")
    lines.append("/// Hermetic formula-level check: recorded oracle sahams vs")
    lines.append("/// `jyotish_tajaka::sahams` over the recorded positions/lagna.")
    lines.append("/// Goal: every saham within 0.002 deg; the observed max is")
    lines.append("/// printed by the test (expected <= ~0.001 deg, planet-position")
    lines.append("/// inputs being oracle-exact recorded values).")
    lines.append("#[test]")
    lines.append("fn saham_formula_matches_oracle_vectors() {")
    lines.append("    use jyotish_tajaka::{sahams, ChartPositions};")
    lines.append("    let mut global_max = 0.0f64;")
    lines.append("    for sample in SAMPLES {")
    lines.append("        let pos = ChartPositions {")
    lines.append("            lons: sample.lons,")
    lines.append("            lagna_lon: sample.lagna_lon,")
    lines.append("        };")
    lines.append("        let got: Vec<(String, f64)> = sahams(&pos, sample.night_time_at_pravesh);")
    lines.append("        assert_eq!(got.len(), 36, \"{}: saham count\", sample.label);")
    lines.append("        let mut sample_max = 0.0f64;")
    lines.append("        for (name, expected) in sample.sahams {")
    lines.append("            let Some(expected) = expected else { continue }; // oracle error in JSON")
    lines.append("            let (_, value) = got")
    lines.append("                .iter()")
    lines.append("                .find(|(n, _)| n == name)")
    lines.append("                .unwrap_or_else(|| panic!(\"{}: missing saham {name}\", sample.label));")
    lines.append("            let diff = (*value - expected + 540.0).rem_euclid(360.0) - 180.0;")
    lines.append("            if diff.abs() > 0.0005 {")
    lines.append("                eprintln!(\"{}: {name} diff {diff:+.6} (got {value:.6}, expected {expected:.6})\", sample.label);")
    lines.append("            }")
    lines.append("            sample_max = sample_max.max(diff.abs());")
    lines.append("            assert!(")
    lines.append("                diff.abs() <= 0.002,")
    lines.append("                \"{}: saham {name} got {value:.6} expected {expected:.6} diff {diff:+.6}\",")
    lines.append("                sample.label")
    lines.append("            );")
    lines.append("        }")
    lines.append("        eprintln!(\"{}: max saham diff {:.6} deg\", sample.label, sample_max);")
    lines.append("        global_max = global_max.max(sample_max);")
    lines.append("    }")
    lines.append("    eprintln!(\"global max saham diff {:.6} deg\", global_max);")
    lines.append("}")
    lines.append("")
    os.makedirs(os.path.dirname(OUT_RS), exist_ok=True)
    with open(OUT_RS, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(lines))


if __name__ == "__main__":
    main()
