// Temporary verification driver (not shipped): compares the Rust
// port against parity/tajaka_vectors.json on the real Swiss
// ephemeris (Lahiri, Mean nodes via the trait).
use jyotish_core::{jd_ut_to_local_tuple, tuple_to_jd_local};
use jyotish_ephem::{AyanamsaMode, Ephemeris, SwissEphemeris};
use jyotish_tajaka::tajaka_annual;

fn main() {
    let eph = SwissEphemeris::with_ephe_path(
        AyanamsaMode::Lahiri,
        r"D:\Astrology\PyJHora-HF-Space\jhora\data\ephe",
    );
    let _ = eph.planet_longitude(2447892.794444, 0).unwrap();

    let samples: [(&str, (i64, i64, i64, f64), f64, f64, f64, i64, i64); 6] = [
        // label, (y,m,d,fh), tz, lat, lon, birth_year, target
        (
            "Delhi-1990>1990",
            (1990, 1, 1, 12.566667),
            5.5,
            28.6139,
            77.209,
            1990,
            1990,
        ),
        (
            "Delhi-1990>2026",
            (1990, 1, 1, 12.566667),
            5.5,
            28.6139,
            77.209,
            1990,
            2026,
        ),
        (
            "Mumbai-2000>2000",
            (2000, 2, 29, 23.983333),
            5.5,
            19.076,
            72.8777,
            2000,
            2000,
        ),
        (
            "Mumbai-2000>2026",
            (2000, 2, 29, 23.983333),
            5.5,
            19.076,
            72.8777,
            2000,
            2026,
        ),
        (
            "Sydney-2025>2025",
            (2025, 12, 31, 18.75),
            11.0,
            -33.8688,
            151.2093,
            2025,
            2025,
        ),
        (
            "Sydney-2025>2026",
            (2025, 12, 31, 18.75),
            11.0,
            -33.8688,
            151.2093,
            2025,
            2026,
        ),
    ];
    for (label, tuple, tz, lat, lon, _by, target) in samples {
        let birth_ut = tuple_to_jd_local(tuple) - tz / 24.0;
        let annual = tajaka_annual(&eph, birth_ut, tz, target, lat, lon).unwrap();
        let c = &annual.chart;
        let (y, m, d, fh) = jd_ut_to_local_tuple(c.pravesh_jd_ut, tz);
        let hh = fh.floor() as i64;
        let mi = ((fh - hh as f64) * 60.0).floor() as i64;
        let ss = ((fh - hh as f64) * 3600.0 - mi as f64 * 60.0).round() as i64;
        println!(
            "{label}: pravesh {y}-{m:02}-{d:02} {hh:02}:{mi:02}:{ss:02} lagna {} {:.6} ({:.6}) muntha={} lord={:?}/{:?} sahams={} yoga_keys={:?}",
            jyotish_core::SIGN_CODES[c.lagna_sign],
            c.lagna_deg,
            c.lagna_longitude_deg,
            c.muntha_sign,
            c.lord_of_year_raw,
            c.lord_of_year_error,
            annual.sahams.len(),
            annual.yogas_detected().iter().map(|(k, _)| k.clone()).collect::<Vec<_>>(),
        );
        for (n, v) in annual.sahams.iter().take(3) {
            println!("    saham {n} = {v:.6}");
        }
        for want in ["roga", "mrithyu", "karma"] {
            let (n, v) = annual.sahams.iter().find(|(n, _)| n == want).unwrap();
            println!("    saham {n} = {v:.6}");
        }
    }
}
