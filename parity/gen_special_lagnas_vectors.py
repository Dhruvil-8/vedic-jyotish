"""Generate extended special-lagna + chara-karaka parity vectors.

Oracle (read-only): direct jhora calls under app.service.setup_profile
({"ayanamsa": "Lahiri", "node_type": "Mean"}) — profile setup only;
values come from jhora modules:
  - drik.hora_lagna/ghati_lagna/bhava_lagna/vighati_lagna/
    pranapada_lagna/sree_lagna/indu_lagna/bhrigu_bindhu_lagna
    (drik.py special_ascendant family, 2056-2239)
  - drik.sunrise / solar_longitude / lunar_longitude
  - house.chara_karakas (house.py:192-205) on charts.rasi_chart
    positions + charts.navamsa_chart for the AK navamsa sign
    (intended semantics of service.py:684-688)
  - cross-check: service._special_lagnas field shape/values

Provenance note (service bug): the hosted service's _karakas_block
(service.py:291-332) mis-maps house.chara_karakas' integer list
(it expects label tuples), returns [], and therefore omits
Karakamsa from chart/full payloads today (probed live: []). The
vectors below record the *intended* house.chara_karakas ordering
and AK navamsa sign, which is what the Rust port implements.

Provenance note (BBL node): drik.bhrigu_bindhu_lagna uses
const._RAHU, which stays swe.TRUE_NODE even under Mean profiles
(const.set_node_mode ignores its argument, const.py:148-157),
while chart positions carry the mean node. Both Rahu longitudes
(mean node from rasi_chart positions, and the drik BBL oracle
value) are recorded; the checker gates BBL against the
mean-profile midpoint and prints the true-node delta.

Births/jd from parity/panchanga_vectors.json (jd_local/jd_ut,
lat/lon/tz). PYJHORA_DIR env overrides the oracle checkout
(default PyJHora-HF-Space).

Writes special_lagnas_vectors.json next to this script:
{samples:[{label, birth, jd_ut, jd_local, tz_hours, lat_deg, lon_deg,
sunrise:{jd_ut, hours_local}, sun_longitude_deg, moon_longitude_deg,
ascendant_deg, special_lagnas:{HL:{sign,sign_degree,longitude_deg},
GL,BL,VL,PP,SL,IL,BBL}, mean_rahu_longitude_deg,
chara_karakas:[ids AK first], atmakaraka, karakamsa_sign,
service_special_lagnas:{...field shape...}}], oracle_notes:[...]}.
"""
import contextlib
import io
import json
import os
import sys
from pathlib import Path

ORACLE_DIR = os.environ.get("PYJHORA_DIR", os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "PyJHora-HF-Space"))
sys.path.insert(0, ORACLE_DIR)

LABELS = ["Delhi-1990", "Mumbai-2000", "Sydney-2025"]
LAGNA_FNS = [
    ("HL", "hora_lagna"), ("GL", "ghati_lagna"), ("BL", "bhava_lagna"),
    ("VL", "vighati_lagna"), ("PP", "pranapada_lagna"),
    ("SL", "sree_lagna"), ("IL", "indu_lagna"), ("BBL", "bhrigu_bindhu_lagna"),
]


def main() -> None:
    import app.service as service
    from jhora import utils
    from jhora.panchanga import drik
    from jhora.horoscope.chart import charts, house

    here = Path(__file__).resolve().parent
    panchanga = json.loads((here / "panchanga_vectors.json").read_text(encoding="utf-8"))
    by_label = {s["label"]: s for s in panchanga["samples"]}

    samples_out = []
    with service.COMPUTE_LOCK:
        with contextlib.redirect_stdout(io.StringIO()):
            service.setup_profile({"ayanamsa": "Lahiri", "node_type": "Mean"})

        def quiet(fn, *a, **kw):
            with contextlib.redirect_stdout(io.StringIO()):
                return fn(*a, **kw)

        for label in LABELS:
            src = by_label[label]
            birth = src["birth"]
            tz = float(birth["timezone_offset_hours"])
            jd_local = float(src["jd_local"])
            jd_ut = float(src["jd_ut"])
            place = drik.Place(birth["city"], birth["lat"], birth["lon"], tz)

            def lagna_record(v):
                sign = int(v[0]) % 12
                deg = float(v[1]) % 30.0
                return {"sign": sign, "sign_degree": round(deg, 6),
                        "longitude_deg": round(sign * 30.0 + deg, 6)}

            special = {}
            for key, fn_name in LAGNA_FNS:
                v = quiet(getattr(drik, fn_name), jd_local, place)
                special[key] = lagna_record(v)

            srise = quiet(drik.sunrise, jd_local, place)
            sunrise_jd_local = float(srise[2])
            sunrise_rec = {
                "jd_ut": round(sunrise_jd_local - tz / 24.0, 9),
                "jd_local": round(sunrise_jd_local, 9),
                "hours_local": round(float(srise[0]), 9),
            }

            pp = quiet(charts.rasi_chart, jd_local, place)
            asc_sign, asc_deg = pp[0][1]
            ascendant_deg = float(asc_sign) * 30.0 + float(asc_deg)
            # Mean-node Rahu as carried by chart positions (planet id 7
            # in the rasi_chart list, converted to full longitude).
            mean_rahu_lon = None
            for pid, (h, lon) in pp:
                if pid == 7:
                    mean_rahu_lon = float(h) * 30.0 + float(lon)
            karakas = [int(x) for x in quiet(house.chara_karakas, pp)]
            ak = karakas[0]
            d9 = quiet(charts.navamsa_chart, pp)
            karakamsa_sign = int(d9[ak + 1][1][0])

            svc = quiet(service._special_lagnas, jd_local, place,
                        service.S.SIGN_CODES[asc_sign], {}, karakamsa_sign)

            samples_out.append({
                "label": label,
                "birth": dict(birth),
                "jd_ut": jd_ut,
                "jd_local": jd_local,
                "tz_hours": tz,
                "lat_deg": float(birth["lat"]),
                "lon_deg": float(birth["lon"]),
                "sunrise": sunrise_rec,
                "sun_longitude_deg": round(quiet(drik.solar_longitude, jd_ut), 6),
                "moon_longitude_deg": round(quiet(drik.lunar_longitude, jd_ut), 6),
                "ascendant_deg": round(ascendant_deg, 6),
                "special_lagnas": special,
                "mean_rahu_longitude_deg": round(mean_rahu_lon, 6) if mean_rahu_lon else None,
                "chara_karakas": karakas,
                "atmakaraka": ak,
                "karakamsa_sign": karakamsa_sign,
                "service_special_lagnas": svc,
            })
            print(f"{label}: HL={special['HL']} AK={ak} karakamsa={karakamsa_sign}")

    payload = {
        "generated_by": "gen_special_lagnas_vectors.py",
        "oracle": "jhora.panchanga.drik special_ascendant family + "
                  "jhora.horoscope.chart house.chara_karakas/charts.navamsa_chart "
                  "(Lahiri/Mean profile via app.service.setup_profile)",
        "samples": samples_out,
        "oracle_notes": [
            "service._karakas_block returns [] (label-mapping bug on the "
            "integer list from house.chara_karakas) so hosted chart/full "
            "omits Karakamsa today; chara_karakas/atmakaraka/karakamsa_sign "
            "here record the intended house.chara_karakas + D9 semantics.",
            "BBL: drik.bhrigu_bindhu_lagna uses const._RAHU = swe.TRUE_NODE "
            "even under Mean profiles (const.set_node_mode ignores its "
            "argument); mean_rahu_longitude_deg is recorded separately so "
            "the checker can gate the Rust mean-profile BBL against the "
            "mean-node midpoint and print the true-node delta.",
            "sunrise.jd_ut = sunrise jd_local - tz/24.",
        ],
    }
    out_path = here / "special_lagnas_vectors.json"
    out_path.write_text(json.dumps(payload, indent=2) + "\n", encoding="utf-8")
    print(f"wrote {out_path}")


if __name__ == "__main__":
    main()
