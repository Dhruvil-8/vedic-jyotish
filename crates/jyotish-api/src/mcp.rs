// SPDX-License-Identifier: AGPL-3.0-or-later
//! MCP server (hand-rolled JSON-RPC), following the proven
//! line-delimited loop shape of the sibling jhora-mcp-rust server
//! (reimplemented here, not copied): `initialize` / `ping` /
//! `tools/list` / `tools/call`, notifications ignored. One pure core
//! ([`handle_mcp_request`]) serves both transports: the stdio loop
//! (`run_stdio`, binary `mcp` mode) and HTTP `POST /mcp/` in `rest.rs`
//! (plain request/response JSON-RPC 2.0, `application/json`;
//! simplifications vs hosted FastMCP streamable HTTP: no SSE
//! streaming, no session ids; notifications -> 202 empty).
//!
//! Only tools backed by real implementations in this service are
//! listed: `calculate_full_chart`, `get_dasha_periods` (Vimshottari +
//! graha dispatcher + rasi systems + annual systems + Sudarsana, all
//! via the hosted `system` parameter), `calculate_transits`,
//! `get_panchanga`, `get_bhava_chalit_chart`, `match_compatibility`,
//! `get_sphutas`, `get_doshas`, `get_argala`, `get_yogas`,
//! `get_longevity_classification`, `get_strengths`,
//! `get_annual_dasha`, `get_tajaka_annual_chart`, `get_next_eclipse`,
//! `list_eclipses` (hosted tool names). Hosted-only-for-now tools
//! (search_city) are excluded rather than advertised as stubs.

use std::io::{BufRead, Write};

use serde_json::{json, Value};

use crate::config::{ephemeris_for_profile, ephemeris_lahiri, Config};
use crate::error::ApiError;
use crate::service;

const SERVER_NAME: &str = "jyotish-api";
const PROTOCOL_VERSION: &str = "2025-03-26";

fn birth_schema() -> Value {
    json!({
        "type": "object",
        "description": "{date:\"DD/MM/YYYY\", time:\"HH:MM\", city?, lat, lon, timezone_offset_hours}",
        "properties": {
            "date": {"type": "string", "description": "DD/MM/YYYY"},
            "time": {"type": "string", "description": "HH:MM 24h local (seconds optional)"},
            "city": {"type": "string"},
            "lat": {"type": "number"},
            "lon": {"type": "number"},
            "timezone_offset_hours": {"type": "number", "description": "UTC offset in hours, e.g. 5.5"},
            "timezone": {"type": "number", "description": "alias for timezone_offset_hours"}
        },
        "required": ["date", "time", "lat", "lon"]
    })
}

fn profile_schema() -> Value {
    json!({
        "type": "object",
        "description": "{ayanamsa:\"Lahiri\"|\"Raman\"|\"KP\"|\"Tropical\"|\"SuryaSiddhanta\"|\"SsCitra\"|\"True-Lahiri\"|..., node_type:\"Mean\", house_system:\"WholeSign\", dasha_year:\"Sidereal365.256363004\"|\"Savana360\"|\"Tropical365.2422\"|\"MeanSidereal365.256364\"|\"Lunar354.36707\"} (all optional, defaults Lahiri/Mean/Sidereal; dasha_start birth|pre_birth)",
        "properties": {
            "ayanamsa": {"type": "string"},
            "node_type": {"type": "string"},
            "house_system": {"type": "string"},
            "dasha_year": {"type": "string"},
            "dasha_start": {"type": "string"}
        }
    })
}

fn tool(name: &str, description: &str, input_schema: Value) -> Value {
    json!({
        "name": name,
        "description": description,
        "inputSchema": input_schema,
        "annotations": {
            "readOnlyHint": true,
            "idempotentHint": true
        }
    })
}

/// Tool definitions advertised by `tools/list` (exactly the implemented set).
pub fn tool_defs() -> Value {
    let birth = birth_schema();
    let profile = profile_schema();
    json!([
        tool(
            "calculate_full_chart",
            "Full natal chart: longitudes, vargas D1-D60, houses, ashtakavarga, jaimini arudhas/varnada, Vimshottari timeline, panchanga essentials. birth_data: {date, time, city?, lat, lon, timezone_offset_hours}; profile defaults Lahiri/Mean/WholeSign.",
            json!({"type": "object", "properties": {
                "birth_data": birth.clone(),
                "profile": profile.clone(),
                "modules": {"type": "array", "items": {"type": "string"}}
            }, "required": ["birth_data"]})
        ),
        tool(
            "get_complete_chart",
            "Canonical aggregate chart for clients: core chart + rich panchanga + strength + doshas + yogas + sphutas + bhava-chalit + Chara dasha + Moon block in one JSON. Prefer this for web/desktop/skill ingestion; use calculate_full_chart for the hosted-parity subset.",
            json!({"type": "object", "properties": {"birth_data": birth.clone(), "profile": profile.clone()}, "required": ["birth_data"]})
        ),
        tool(
            "get_rasi_chart",
            "Rasi (D1) chart: ascendant, planetary table, houses, upagrahas, jaimini arudhas/varnada/special lagnas, ashtakavarga and panchanga essentials.",
            json!({"type": "object", "properties": {"birth_data": birth.clone(), "profile": profile.clone()}, "required": ["birth_data"]})
        ),
        tool(
            "get_varga_chart",
            "One divisional chart (D2-D150; standard D2-D60 plus D81/D108/D144/D150). Division defaults to D10. Optional method/base_rasi/count_from_end_of_sign select the same PyJHora chart_method and custom-dispatch options as charts.divisional_positions_from_rasi_positions.",
            json!({"type": "object", "properties": {
                "birth_data": birth.clone(),
                "profile": profile.clone(),
                "division": {"type": "string", "default": "D10"},
                "method": {"type": "integer"},
                "chart_method": {"type": "integer"},
                "base_rasi": {"type": "integer"},
                "count_from_end_of_sign": {"type": "boolean"}
            }, "required": ["birth_data"]})
        ),
        tool(
            "get_muhurta_windows",
            "Panchanga at a place-moment plus amrit kaalam windows and the task echo. Use evaluate_muhurtha for the electional verdict.",
            json!({"type": "object", "properties": {
                "date": {"type": "string"},
                "time": {"type": "string", "default": "12:00"},
                "latitude": {"type": "number"},
                "longitude": {"type": "number"},
                "timezone_offset_hours": {"type": "number"},
                "place_name": {"type": "string", "default": "Custom"},
                "task": {"type": "string"},
                "rise_set_mode": {"type": "string", "enum": ["apparent", "hindu"]}
            }, "required": ["date", "latitude", "longitude", "timezone_offset_hours"]})
        ),
        tool(
            "get_dasha_periods",
            "Dasha timeline (system param, mirroring hosted get_dasha_periods): Vimshottari/Tribhagi (level 1-3), graha dispatcher systems (ashtottari, yogini, moola, kaala, ...), rasi systems (Narayana, Sudasa, Drig, ..., Varnada, Chakra), Sudarsana, and annual systems (Mudda, Patyayini, VarshaNarayana, VarshaVimsottari; years_completed=1 via this tool). profile.dasha_year applies to Vimshottari and graha systems.",
            json!({"type": "object", "properties": {
                "birth_data": birth.clone(),
                "system": {"type": "string", "default": "Vimshottari"},
                "level": {"type": "integer", "default": 3, "minimum": 1, "maximum": 3},
                "depth": {"type": "integer", "minimum": 1, "maximum": 3},
                "seed_star": {"type": "integer", "minimum": 1, "maximum": 27},
                "antardhasa_option": {"type": "integer", "minimum": 1, "maximum": 6},
                "profile": profile.clone()
            }, "required": ["birth_data"]})
        ),
        tool(
            "calculate_transits",
            "Transits at a moment: signs/degrees/houses from natal Lagna and Moon, Sade Sati phase. transit_date is DD/MM/YYYY local at the transit place.",
            json!({"type": "object", "properties": {
                "birth_data": birth.clone(),
                "transit_date": {"type": "string"},
                "transit_time": {"type": "string", "default": "12:00"},
                "transit_tz_offset_hours": {"type": "number"},
                "profile": profile.clone()
            }, "required": ["birth_data", "transit_date"]})
        ),
        tool(
            "get_panchanga",
            "Panchanga at a local date/time: tithi, nakshatra, yoga, karana, sunrise/sunset, moonrise/moonset, kaala windows, abhijit, shubha hora.",
            json!({"type": "object", "properties": {
                "date": {"type": "string"},
                "time": {"type": "string", "default": "12:00"},
                "latitude": {"type": "number"},
                "longitude": {"type": "number"},
                "timezone_offset_hours": {"type": "number"},
                "place_name": {"type": "string", "default": "Custom"},
                "rise_set_mode": {"type": "string", "enum": ["apparent", "hindu"]}
            }, "required": ["date", "latitude", "longitude", "timezone_offset_hours"]})
        ),
        tool(
            "evaluate_muhurtha",
            "Electional verdict for a place-moment: score/quality, Tarabala, Chandrabala, Disha Shoola, positive/negative factors and recommendation. Optional birth Moon nakshatra/sign enable the personal limbs. rise_set_mode defaults to hindu (PyJHora/JHora parity); use apparent for civil upper-limb sunrise.",
            json!({"type": "object", "properties": {
                "date": {"type": "string"},
                "time": {"type": "string", "default": "12:00"},
                "latitude": {"type": "number"},
                "longitude": {"type": "number"},
                "timezone_offset_hours": {"type": "number"},
                "place_name": {"type": "string", "default": "Custom"},
                "activity": {"type": "string", "default": "general"},
                "direction": {"type": "string"},
                "birth_moon_nakshatra": {"type": "string"},
                "birth_moon_sign": {"type": "string"},
                "rise_set_mode": {"type": "string", "enum": ["apparent", "hindu"]}
            }, "required": ["date", "latitude", "longitude", "timezone_offset_hours"]})
        ),
        tool(
            "search_city",
            "City/place search via Photon (OpenStreetMap). Returns a list with name, city, state, country, label, latitude, longitude and timezone_offset_hours (null when unresolved). Queries leave the server to Photon.",
            json!({"type": "object", "properties": {
                "query": {"type": "string", "description": "Place query (at least 2 characters); hosted name"},
                "q": {"type": "string", "description": "Alias for query (legacy Rust schema)"},
                "limit": {"type": "integer", "default": 5, "minimum": 1, "maximum": 10}
            }, "required": ["query"]})
        ),
        tool(
            "get_bhava_chalit_chart",
            "Bhava-chalit chart: 12 bhava-madhya spans (begin/madhya/end longitudes) with planets per bhava (KN Rao method 1).",
            json!({"type": "object", "properties": {"birth_data": birth.clone(), "profile": profile.clone()}, "required": ["birth_data"]})
        ),
        tool(
            "match_compatibility",
            "Ashtakoota compatibility (North) or poruthams (South). Each side: {nakshatra_index (1-27), pada} OR {birth_data, profile?}. Confirm boy/girl mapping with the user first; never guess it from names/order.",
            json!({"type": "object", "properties": {
                "boy": {"type": "object"},
                "girl": {"type": "object"},
                "method": {"type": "string", "default": "North"},
                "use_astroyogi_method": {"type": "boolean"}
            }, "required": ["boy", "girl"]})
        ),
        tool(
            "get_sphutas",
            "Sphuta points (tri, beeja, kshetra, prana, yogi, ...) for a birth moment.",
            json!({"type": "object", "properties": {"birth_data": birth.clone(), "profile": profile.clone()}, "required": ["birth_data"]})
        ),
        tool(
            "get_doshas",
            "Engine dosha flags: Kala Sarpa, Manglik, Pitru, Guru Chandala, Kalathra, Ghata, Shrapit, Ganda Moola.",
            json!({"type": "object", "properties": {"birth_data": birth.clone(), "profile": profile.clone()}, "required": ["birth_data"]})
        ),
        tool(
            "get_argala",
            "Jaimini argala/virodhargala per house from lagna.",
            json!({"type": "object", "properties": {"birth_data": birth.clone(), "profile": profile.clone()}, "required": ["birth_data"]})
        ),
        tool(
            "get_yogas",
            "Yoga identifications for the chart: Ava-Saha structured info + the ported classical catalogue subset. Verify against placements before interpreting.",
            json!({"type": "object", "properties": {"birth_data": birth.clone(), "profile": profile.clone()}, "required": ["birth_data"]})
        ),
        tool(
            "get_longevity_classification",
            "Longevity classification (Alpayu/Madhyayu/Poornayu + Balarishta/Alpayu/Madhyayu checks). Calculation data only — not a lifespan or death-timing prediction.",
            json!({"type": "object", "properties": {"birth_data": birth.clone(), "profile": profile.clone()}, "required": ["birth_data"]})
        ),
        tool(
            "get_strengths",
            "Shadbala components/totals, Bhava bala, vimshopaka shadvarga/saptavarga/dasavarga, pancha/dwadhasa vargeeya bala, harsha bala, bhava drishti bala and planet aspect relationship table for a birth moment.",
            json!({"type": "object", "properties": {"birth_data": birth.clone(), "profile": profile.clone()}, "required": ["birth_data"]})
        ),
        tool(
            "get_annual_dasha",
            "Annual dasha periods (Mudda / Patyayini / Varsha Narayana / Varsha Vimsottari) for a completed-years count, mirroring hosted get_annual_dasha.",
            json!({"type": "object", "properties": {
                "birth_data": birth.clone(),
                "system": {"type": "string", "description": "Mudda|Patyayini|VarshaNarayana|VarshaVimsottari"},
                "years_completed": {"type": "integer", "default": 1, "minimum": 1},
                "profile": profile.clone()
            }, "required": ["birth_data", "system"]})
        ),
        tool(
            "get_tajaka_annual_chart",
            "Tajaka Varshaphal annual chart for target_year: annual lagna, planets, lord of the year (or the KeyError-class lord_of_the_year_error), muntha, pravesh dates and yogas. Sahams are computed direct from saham.py (36 values) — the hosted Python service returns {} due to a wrapper arity bug.",
            json!({"type": "object", "properties": {
                "birth_data": birth.clone(),
                "target_year": {"type": "integer"},
                "profile": profile.clone()
            }, "required": ["birth_data", "target_year"]})
        ),
        tool(
            "get_next_eclipse",
            "Next (or previous, if backward) solar/lunar eclipse: subtype, start/maximum/end local times. Solar is local to the place; lunar is global (place sets the display timezone). Magnitude is an additive extension: local solar IMCCE (magnitude_nasa extension), lunar umbral (magnitude_penumbral extension); global solar has none.",
            json!({"type": "object", "properties": {
                "kind": {"type": "string", "description": "\"solar\" or \"lunar\""},
                "date": {"type": "string", "description": "DD/MM/YYYY search start"},
                "time": {"type": "string", "default": "12:00"},
                "latitude": {"type": "number"},
                "longitude": {"type": "number"},
                "timezone_offset_hours": {"type": "number"},
                "place_name": {"type": "string", "default": "Custom"},
                "backward": {"type": "boolean", "default": false}
            }, "required": ["kind", "date", "latitude", "longitude", "timezone_offset_hours"]})
        ),
        tool(
            "list_eclipses",
            "All solar and lunar eclipses whose maximum falls in the given year at the place, mirroring hosted list_eclipses.",
            json!({"type": "object", "properties": {
                "year": {"type": "integer", "minimum": 1800, "maximum": 2600},
                "latitude": {"type": "number"},
                "longitude": {"type": "number"},
                "timezone_offset_hours": {"type": "number"},
                "place_name": {"type": "string", "default": "Custom"}
            }, "required": ["year", "latitude", "longitude", "timezone_offset_hours"]})
        ),
        // --- Extension tools (beyond hosted parity) ---
        tool("get_exact_rise_set", "Exact Swiss sunrise/sunset/moonrise/moonset (null = polar day/night).", json!({"type": "object", "properties": {"date": {"type": "string"}, "time": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}, "elevation_m": {"type": "number"}}, "required": ["date", "lat", "lon", "timezone_offset_hours"]})),
        tool("get_sign_entries", "Next/previous sidereal Sun and Moon sign entries plus Mesha solar-year boundaries.", json!({"type": "object", "properties": {"date": {"type": "string"}, "time": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}}, "required": ["date", "lat", "lon", "timezone_offset_hours"]})),
        tool("get_panchanga_windows", "Tithi/karana spans, Gauri + North Choghadiya windows, next Mesha solar date.", json!({"type": "object", "properties": {"date": {"type": "string"}, "time": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}}, "required": ["date", "lat", "lon", "timezone_offset_hours"]})),
        tool("get_nakshatra_pada", "Pure longitude -> sign/nakshatra/pada partition.", json!({"type": "object", "properties": {"longitude_deg": {"type": "number"}}, "required": ["longitude_deg"]})),
        tool("get_vratha_observances", "Vratha observances for the local date.", json!({"type": "object", "properties": {"date": {"type": "string"}, "time": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}}, "required": ["date", "lat", "lon", "timezone_offset_hours"]})),
        tool("get_vratha_festivals", "Festivals for a date, or a date range via start_date/end_date.", json!({"type": "object", "properties": {"date": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}, "start_date": {"type": "string"}, "end_date": {"type": "string"}}, "required": ["lat", "lon", "timezone_offset_hours"]})),
        tool("get_tithi_pravesha", "Tithi-pravesha search around a birth date.", json!({"type": "object", "properties": {"birth_date": {"type": "string"}, "birth_time": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}, "year_number": {"type": "integer"}, "window_days": {"type": "integer"}}, "required": ["birth_date", "lat", "lon", "timezone_offset_hours"]})),
        tool("get_nakshatra_dates", "Nakshatra-segment dates in a range.", json!({"type": "object", "properties": {"start_date": {"type": "string"}, "end_date": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}, "nakshatra_indices": {"type": "array", "items": {"type": "integer"}}}, "required": ["start_date", "lat", "lon", "timezone_offset_hours"]})),
        tool("get_sankalpa_mantra", "Sankalpa mantra fields for the moment.", json!({"type": "object", "properties": {"date": {"type": "string"}, "time": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}, "ritu_per_solar_tamil_month": {"type": "boolean"}}, "required": ["date", "lat", "lon", "timezone_offset_hours"]})),
        tool("get_conjunctions", "Longitude conjunctions between planets over a date range.", json!({"type": "object", "properties": {"start_date": {"type": "string"}, "end_date": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}, "minimum_separation_deg": {"type": "number"}, "planets_in_same_house": {"type": "boolean"}}, "required": ["start_date", "end_date", "timezone_offset_hours"]})),
        tool("get_pancha_pakshi", "Pancha Pakshi periods; birth_bird optional (derived from nakshatra+paksha).", json!({"type": "object", "properties": {"date": {"type": "string"}, "time": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}, "birth_bird": {"type": "string"}}, "required": ["date", "lat", "lon", "timezone_offset_hours"]})),
        tool("get_surya_siddhanta_positions", "Classical Surya Siddhanta true planet positions.", json!({"type": "object", "properties": {"date": {"type": "string"}, "time": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}}, "required": ["date", "lat", "lon", "timezone_offset_hours"]})),
        tool("get_surya_siddhanta_panchanga", "Classical Surya Siddhanta tithi/nakshatra/solar month.", json!({"type": "object", "properties": {"date": {"type": "string"}, "time": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}}, "required": ["date", "lat", "lon", "timezone_offset_hours"]})),
        tool("get_bhava_spans", "Method-selectable bhava spans (1, 1_start, 2, 5, vehlow, kp, from_mids, equal).", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema(), "method": {"type": "string"}, "ascendant_is_middle": {"type": "boolean"}}, "required": ["birth_data"]})),
        tool("get_graha_arudhas", "Pada (arudha) of each graha plus the Lagna entry.", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema()}, "required": ["birth_data"]})),
        tool("get_stronger_rasi", "Stronger of two rasis by rules 1-5.", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema(), "rasi1": {"type": "integer"}, "rasi2": {"type": "integer"}}, "required": ["birth_data", "rasi1", "rasi2"]})),
        tool("get_arudha_varga", "Bhava arudhas projected into a divisional chart.", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema(), "factor": {"type": "integer"}, "method": {"type": "integer"}}, "required": ["birth_data", "factor"]})),
        tool("get_ashtakavarga_options", "Ashtakavarga with reverse/consolidate/include-lagna + rules A-F.", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema(), "reverse_ashtakavarga": {"type": "boolean"}, "consolidate_houses": {"type": "boolean"}, "include_lagna_as_planet": {"type": "boolean"}, "moon_benefic_9_from_moon": {"type": "boolean"}, "moon_malefic_9_from_mars": {"type": "boolean"}, "moon_benefic_2_from_jupiter": {"type": "boolean"}, "moon_malefic_12_from_jupiter": {"type": "boolean"}, "venus_benefic_4_from_mars": {"type": "boolean"}, "venus_malefic_5_from_mars": {"type": "boolean"}}, "required": ["birth_data"]})),
        tool("get_dasha_applicability", "Conditional graha-dasha applicability for the chart.", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema()}, "required": ["birth_data"]})),
        tool("get_sudarsana", "Sudarsana Chakra rows (fixed depth 2).", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema()}, "required": ["birth_data"]})),
        tool("get_exact_sphutas", "Exact-tier sphutas with GulikaSource labels.", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema()}, "required": ["birth_data"]})),
        tool("get_upagrahas_exact", "Exact-tier Maandi/Gulika.", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema()}, "required": ["birth_data"]})),
        tool("get_gulika_exact", "Exact Gulika longitude.", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema()}, "required": ["birth_data"]})),
        tool("get_classical_yogas", "Full classical yoga catalogue (283/284 keys).", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema()}, "required": ["birth_data"]})),
        tool("get_raja_yogas", "Pair-based raja yogas.", json!({"type": "object", "properties": {"birth_data": birth_schema(), "profile": profile_schema()}, "required": ["birth_data"]})),
        tool("get_eclipse_magnitude", "Local solar eclipse magnitude (IMCCE/NASA/raw attr).", json!({"type": "object", "properties": {"date": {"type": "string"}, "time": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}, "elevation_m": {"type": "number"}}, "required": ["date", "lat", "lon", "timezone_offset_hours"]})),
        tool("get_khanda_ahargana", "Khanda-khaadyaka and Graha-laghavam aharganas.", json!({"type": "object", "properties": {"jd_ut": {"type": "number"}, "date": {"type": "string"}, "time": {"type": "string"}, "lat": {"type": "number"}, "lon": {"type": "number"}, "timezone_offset_hours": {"type": "number"}}})),
    ])
}

fn ok(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}

fn tool_result(id: Value, result: Value, is_error: bool) -> Value {
    let mut r = json!({
        "content": [{"type": "text", "text": result.to_string()}],
        "isError": is_error,
    });
    if is_error {
        if let Some(msg) = result.get("error").and_then(|e| e.as_str()) {
            r["content"][0]["text"] = Value::String(msg.to_string());
        }
    } else if result.is_object() {
        r["structuredContent"] = result;
    }
    ok(id, r)
}

fn arg<'a>(args: &'a Value, key: &str) -> Option<&'a Value> {
    args.get(key)
}

fn required<'a>(args: &'a Value, key: &str) -> Result<&'a Value, ApiError> {
    args.get(key)
        .ok_or_else(|| ApiError::validation(format!("{key} is required")))
}

fn with_profile_ephemeris<F>(cfg: &Config, args: &Value, f: F) -> Result<Value, ApiError>
where
    F: FnOnce(&crate::config::SwissEphemeris) -> Result<Value, ApiError>,
{
    let profile = service::parse_profile(args.get("profile"))?;
    let eph = ephemeris_for_profile(cfg, &profile)?;
    f(&eph)
}

/// Dispatch one `tools/call` invocation to the service layer.
pub fn call_tool(cfg: &Config, name: &str, args: &Value) -> Result<Value, ApiError> {
    match name {
        "calculate_full_chart" => {
            let req = json!({
                "birth_data": required(args, "birth_data")?,
                "profile": arg(args, "profile").cloned().unwrap_or(Value::Null),
                "modules": arg(args, "modules").cloned().unwrap_or(Value::Null),
            });
            with_profile_ephemeris(cfg, args, |eph| service::chart_full(eph, &req))
        }
        "get_complete_chart" => {
            let req = json!({
                "birth_data": required(args, "birth_data")?,
                "profile": arg(args, "profile").cloned().unwrap_or(Value::Null),
            });
            with_profile_ephemeris(cfg, args, |eph| service::chart_complete(eph, &req))
        }
        "get_rasi_chart" => {
            let req = json!({
                "birth_data": required(args, "birth_data")?,
                "profile": arg(args, "profile").cloned().unwrap_or(Value::Null),
            });
            with_profile_ephemeris(cfg, args, |eph| service::chart_rasi(eph, &req))
        }
        "get_varga_chart" => {
            let req = json!({
                "birth_data": required(args, "birth_data")?,
                "profile": arg(args, "profile").cloned().unwrap_or(Value::Null),
                "method": arg(args, "method").cloned().unwrap_or(Value::Null),
                "chart_method": arg(args, "chart_method").cloned().unwrap_or(Value::Null),
                "base_rasi": arg(args, "base_rasi").cloned().unwrap_or(Value::Null),
                "count_from_end_of_sign": arg(args, "count_from_end_of_sign").cloned().unwrap_or(Value::Null),
            });
            let division = arg(args, "division")
                .and_then(Value::as_str)
                .unwrap_or("D10");
            with_profile_ephemeris(cfg, args, |eph| service::chart_varga(eph, &req, division))
        }
        "get_muhurta_windows" => {
            let req = json!({
                "date": required(args, "date")?,
                "time": arg(args, "time").cloned().unwrap_or_else(|| json!("12:00")),
                "lat": required(args, "latitude")?,
                "lon": required(args, "longitude")?,
                "timezone_offset_hours": required(args, "timezone_offset_hours")?,
                "place_name": arg(args, "place_name").cloned().unwrap_or_else(|| json!("Custom")),
                "task": arg(args, "task").cloned().unwrap_or(Value::Null),
                "rise_set_mode": arg(args, "rise_set_mode").cloned().unwrap_or(Value::Null),
            });
            let eph = ephemeris_lahiri(cfg);
            service::muhurta_at(&eph, &req)
        }
        "get_dasha_periods" => {
            let req = json!({
                "birth_data": required(args, "birth_data")?,
                "profile": arg(args, "profile").cloned().unwrap_or(Value::Null),
                "system": arg(args, "system").cloned().unwrap_or_else(|| json!("Vimshottari")),
                "level": arg(args, "level").cloned().unwrap_or_else(|| json!(3)),
                "depth": arg(args, "depth").cloned().unwrap_or(Value::Null),
                "seed_star": arg(args, "seed_star").cloned().unwrap_or(Value::Null),
                "antardhasa_option": arg(args, "antardhasa_option").cloned().unwrap_or(Value::Null),
            });
            with_profile_ephemeris(cfg, args, |eph| service::dasha_periods(eph, &req))
        }
        "calculate_transits" => {
            let birth = required(args, "birth_data")?;
            // Hosted MCP tz fallback: explicit arg, else the birth tz.
            let tz = arg(args, "transit_tz_offset_hours")
                .cloned()
                .or_else(|| birth.get("timezone_offset_hours").cloned())
                .or_else(|| birth.get("timezone").cloned())
                .unwrap_or_else(|| json!(0));
            let req = json!({
                "birth_data": birth,
                "profile": arg(args, "profile").cloned().unwrap_or(Value::Null),
                "transit_date": required(args, "transit_date")?,
                "transit_time": arg(args, "transit_time").cloned().unwrap_or_else(|| json!("12:00")),
                "transit_tz_offset_hours": tz,
            });
            with_profile_ephemeris(cfg, args, |eph| service::transits_at(eph, &req))
        }
        "search_city" => {
            let query = args
                .get("query")
                .or_else(|| args.get("q"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .unwrap_or(5)
                .clamp(1, 10) as usize;
            crate::photon::search(query, limit)
                .map(Value::Array)
                .map_err(ApiError::upstream)
        }
        "get_panchanga" => {
            // Hosted MCP arg names latitude/longitude -> REST lat/lon.
            let req = json!({
                "date": required(args, "date")?,
                "time": arg(args, "time").cloned().unwrap_or_else(|| json!("12:00")),
                "lat": required(args, "latitude")?,
                "lon": required(args, "longitude")?,
                "timezone_offset_hours": required(args, "timezone_offset_hours")?,
                "place_name": arg(args, "place_name").cloned().unwrap_or_else(|| json!("Custom")),
                "rise_set_mode": arg(args, "rise_set_mode").cloned().unwrap_or(Value::Null),
            });
            let eph = ephemeris_lahiri(cfg);
            service::panchanga_at(&eph, &req)
        }
        "evaluate_muhurtha" => {
            let req = json!({
                "date": required(args, "date")?,
                "time": arg(args, "time").cloned().unwrap_or_else(|| json!("12:00")),
                "lat": required(args, "latitude")?,
                "lon": required(args, "longitude")?,
                "timezone_offset_hours": required(args, "timezone_offset_hours")?,
                "place_name": arg(args, "place_name").cloned().unwrap_or_else(|| json!("Custom")),
                "activity": arg(args, "activity").cloned().unwrap_or_else(|| json!("general")),
                "direction": arg(args, "direction").cloned().unwrap_or(Value::Null),
                "birth_moon_nakshatra": arg(args, "birth_moon_nakshatra").cloned().unwrap_or(Value::Null),
                "birth_moon_sign": arg(args, "birth_moon_sign").cloned().unwrap_or(Value::Null),
                "rise_set_mode": arg(args, "rise_set_mode").cloned().unwrap_or(Value::Null),
            });
            let eph = ephemeris_lahiri(cfg);
            service::muhurtha_evaluate(&eph, &req)
        }
        "get_bhava_chalit_chart" => {
            let req = json!({
                "birth_data": required(args, "birth_data")?,
                "profile": arg(args, "profile").cloned().unwrap_or(Value::Null),
            });
            with_profile_ephemeris(cfg, args, |eph| service::bhava_chalit(eph, &req))
        }
        "match_compatibility" => {
            let req = json!({
                "boy": required(args, "boy")?,
                "girl": required(args, "girl")?,
                "method": arg(args, "method").cloned().unwrap_or_else(|| json!("North")),
                "use_astroyogi_method": arg(args, "use_astroyogi_method").cloned().unwrap_or(Value::Null),
            });
            let eph = ephemeris_lahiri(cfg);
            service::compatibility_handler(&eph, &req)
        }
        "get_sphutas"
        | "get_doshas"
        | "get_argala"
        | "get_yogas"
        | "get_longevity_classification"
        | "get_strengths" => {
            let req = json!({
                "birth_data": required(args, "birth_data")?,
                "profile": arg(args, "profile").cloned().unwrap_or(Value::Null),
            });
            with_profile_ephemeris(cfg, args, |eph| match name {
                "get_sphutas" => service::sphutas_block(eph, &req),
                "get_doshas" => service::doshas_block(eph, &req),
                "get_argala" => service::argala_block(eph, &req),
                "get_yogas" => service::yogas_block(eph, &req),
                "get_strengths" => service::strength_handler(eph, &req),
                _ => service::longevity_block(eph, &req),
            })
        }
        "get_annual_dasha" => {
            // Hosted MCP: get_annual_dasha(birth_data, system,
            // years_completed=1, profile=None).
            let req = json!({
                "birth_data": required(args, "birth_data")?,
                "profile": arg(args, "profile").cloned().unwrap_or(Value::Null),
                "system": required(args, "system")?,
                "years_completed": arg(args, "years_completed").cloned().unwrap_or_else(|| json!(1)),
            });
            with_profile_ephemeris(cfg, args, |eph| service::annual_dasha(eph, &req))
        }
        "get_tajaka_annual_chart" => {
            // Hosted MCP: (birth_data, target_year, profile=None).
            let req = json!({
                "birth_data": required(args, "birth_data")?,
                "profile": arg(args, "profile").cloned().unwrap_or(Value::Null),
                "target_year": required(args, "target_year")?,
            });
            with_profile_ephemeris(cfg, args, |eph| service::tajaka_handler(eph, &req))
        }
        "get_next_eclipse" => {
            // Hosted MCP arg names latitude/longitude -> REST lat/lon.
            let req = json!({
                "kind": arg(args, "kind").cloned().unwrap_or_else(|| json!("solar")),
                "date": required(args, "date")?,
                "time": arg(args, "time").cloned().unwrap_or_else(|| json!("12:00")),
                "lat": required(args, "latitude")?,
                "lon": required(args, "longitude")?,
                "timezone_offset_hours": required(args, "timezone_offset_hours")?,
                "place_name": arg(args, "place_name").cloned().unwrap_or_else(|| json!("Custom")),
                "backward": arg(args, "backward").cloned().unwrap_or(json!(false)),
            });
            let eph = ephemeris_lahiri(cfg);
            service::eclipse_handler(&eph, &req)
        }
        "list_eclipses" => {
            let year = required(args, "year")?
                .as_i64()
                .ok_or_else(|| ApiError::validation("year must be an integer"))?;
            let lat = required(args, "latitude")?
                .as_f64()
                .ok_or_else(|| ApiError::validation("latitude must be a number"))?;
            let lon = required(args, "longitude")?
                .as_f64()
                .ok_or_else(|| ApiError::validation("longitude must be a number"))?;
            let tz = required(args, "timezone_offset_hours")?
                .as_f64()
                .ok_or_else(|| ApiError::validation("timezone_offset_hours must be a number"))?;
            if !(1800..=2600).contains(&year) {
                return Err(ApiError::validation("year must be between 1800 and 2600"));
            }
            let year = i32::try_from(year)
                .map_err(|_| ApiError::validation("year out of range"))?;
            let eph = ephemeris_lahiri(cfg);
            service::eclipses_in_year_handler(&eph, year, lat, lon, tz)
        }
        // --- Extension tools (beyond hosted parity) ---
        "get_exact_rise_set" => crate::ext::exact_rise_set(cfg, args),
        "get_sign_entries" => crate::ext::sign_entries(cfg, args),
        "get_panchanga_windows" => crate::ext::panchanga_windows(cfg, args),
        "get_nakshatra_pada" => crate::ext::nakshatra_pada_ext(args),
        "get_vratha_observances" => crate::ext::vratha_observances(cfg, args),
        "get_vratha_festivals" => crate::ext::vratha_festivals(cfg, args),
        "get_tithi_pravesha" => crate::ext::vratha_tithi_pravesha(cfg, args),
        "get_nakshatra_dates" => crate::ext::vratha_nakshatra_dates(cfg, args),
        "get_sankalpa_mantra" => crate::ext::vratha_sankalpa(cfg, args),
        "get_conjunctions" => crate::ext::vratha_conjunctions(cfg, args),
        "get_pancha_pakshi" => crate::ext::pancha_pakshi(cfg, args),
        "get_surya_siddhanta_positions" => crate::ext::surya_positions(cfg, args),
        "get_surya_siddhanta_panchanga" => crate::ext::surya_panchanga(cfg, args),
        "get_bhava_spans" => crate::ext::chart_bhava_spans(cfg, args),
        "get_graha_arudhas" => crate::ext::chart_graha_arudhas(cfg, args),
        "get_stronger_rasi" => crate::ext::chart_stronger_rasi(cfg, args),
        "get_arudha_varga" => crate::ext::chart_arudha_varga(cfg, args),
        "get_ashtakavarga_options" => crate::ext::chart_ashtakavarga_options(cfg, args),
        "get_dasha_applicability" => crate::ext::dasha_applicability(cfg, args),
        "get_sudarsana" => crate::ext::dasha_sudarsana(cfg, args),
        "get_exact_sphutas" => crate::ext::sphuta_exact(cfg, args),
        "get_upagrahas_exact" => crate::ext::upagrahas_exact(cfg, args),
        "get_gulika_exact" => crate::ext::gulika_exact(cfg, args),
        "get_classical_yogas" => crate::ext::yogas_classical(cfg, args),
        "get_raja_yogas" => crate::ext::yogas_raja(cfg, args),
        "get_eclipse_magnitude" => crate::ext::eclipse_magnitude(cfg, args),
        "get_khanda_ahargana" => crate::ext::khanda_ahargana(args),
        _ => Err(ApiError::validation(format!("unknown tool: {name}"))),
    }
}

fn handle_call(cfg: &Config, id: Value, req: &Value) -> Value {
    let params = req.get("params").cloned().unwrap_or(Value::Null);
    let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
    let args = params.get("arguments").cloned().unwrap_or(Value::Null);
    match call_tool(cfg, name, &args) {
        Ok(v) => tool_result(id, v, false),
        Err(e) => tool_result(id, json!({"error": e.detail()}), true),
    }
}

/// Handle one parsed JSON-RPC message. Returns `None` for notifications
/// (no `id`). Pure enough to unit-test without stdio. Shared by the
/// stdio loop and the HTTP `POST /mcp/` transport (plain JSON-RPC 2.0
/// request/response — no SSE streaming, no session ids; notifications
/// get no body, which HTTP maps to 202).
pub fn handle_mcp_request(req: &Value, state: &Config) -> Option<Value> {
    handle_request(state, req)
}

/// Backwards-compatible alias (argument order `cfg, req`).
pub fn handle_request(cfg: &Config, req: &Value) -> Option<Value> {
    // JSON-RPC 2.0 notification semantics: a message without `id` is a
    // notification and MUST NOT receive a response (the server may
    // perform side effects, but this read-only server has none worth
    // executing). Return `None` before any method dispatch, so
    // `initialize`/`tools/list`/`tools/call` sent as notifications do
    // not execute or reply.
    req.get("id")?;
    let method = req.get("method").and_then(|m| m.as_str()).unwrap_or("");
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    match method {
        "initialize" => Some(ok(
            id,
            json!({
                "protocolVersion": PROTOCOL_VERSION,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": SERVER_NAME, "version": crate::rest::VERSION},
                "instructions": "Vedic Jyotish calculation engine (REST + MCP). Call `search_city` first if you only have a city name. Use `chart_complete` for a full birth chart in one call (D1, vargas, dashas, strengths, sphutas, yogas, doshas, upagrahas, special lagnas), or targeted tools: `chart_varga` (division D1..D150, optional chart_method), `chart_dasha` (Vimshottari/Yogini/Ashtottari/Chara/Narayana/etc.), `chart_strength` (Shadbala/Vimshopaka/Bhava Bala), `chart_sphutas`, `chart_panchanga` (rise_set_mode hindu|apparent), `chart_calendar` (monthly lunar/solar calendar + festivals), `chart_transits` (live Gochar), `match_compatibility` (accepts full birth_data or {nakshatra_index, pada} shorthand), `chart_tajaka` (Varshaphala). Default profile: Lahiri, Mean node, WholeSign, Sidereal365.256363004, dasha_start='birth'. For Jagannatha Hora matching pass ayanamsa='TrueChitra', node_type='True', dasha_year='Sidereal365.256363004', dasha_start='pre_birth' (and chart_method=1 for D2 Uma Shambhu).",
            }),
        )),
        "ping" => Some(ok(id, json!({}))),
        "tools/list" => Some(ok(id, json!({"tools": tool_defs()}))),
        "tools/call" => Some(handle_call(cfg, id, req)),
        _ => Some(json!({
            "jsonrpc": "2.0", "id": id,
            "error": {"code": -32601, "message": "method not found"},
        })),
    }
}

/// Maximum accepted stdio JSON-RPC line length (bytes). Lines longer
/// than this are drained and skipped with a stderr diagnostic instead
/// of being buffered without bound (a single oversized line cannot
/// exhaust memory).
pub const MAX_STDIO_LINE_BYTES: usize = 8 * 1024 * 1024;

enum CappedLine {
    Line(String),
    TooLong,
    Eof,
}

/// Read one `\n`-terminated line, capping the retained bytes at `max`.
/// Bytes beyond the cap are consumed and discarded so the stream stays
/// aligned to the next line.
fn read_line_capped<R: BufRead>(reader: &mut R, max: usize) -> std::io::Result<CappedLine> {
    let mut out: Vec<u8> = Vec::new();
    let mut too_long = false;
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            if out.is_empty() && !too_long {
                return Ok(CappedLine::Eof);
            }
            break;
        }
        let newline = buf.iter().position(|&b| b == b'\n');
        let (chunk_len, consumed) = match newline {
            Some(i) => (i, i + 1),
            None => (buf.len(), buf.len()),
        };
        if !too_long {
            if out.len() + chunk_len > max {
                too_long = true;
                out.clear();
            } else {
                out.extend_from_slice(&buf[..chunk_len]);
            }
        }
        reader.consume(consumed);
        if newline.is_some() {
            break;
        }
    }
    if too_long {
        Ok(CappedLine::TooLong)
    } else {
        Ok(CappedLine::Line(String::from_utf8_lossy(&out).into_owned()))
    }
}

/// Stdio loop: one JSON-RPC message per line on stdin, one line per
/// response on stdout. Unparseable and over-long lines are skipped
/// (no stdout noise; over-long lines get a stderr diagnostic).
pub fn run_stdio(cfg: &Config) {
    let stdin = std::io::stdin();
    let mut reader = stdin.lock();
    let mut out = std::io::stdout();
    loop {
        let line = match read_line_capped(&mut reader, MAX_STDIO_LINE_BYTES) {
            Ok(CappedLine::Line(line)) => line,
            Ok(CappedLine::TooLong) => {
                eprintln!(
                    "jyotish-api mcp: input line exceeds {MAX_STDIO_LINE_BYTES} bytes; skipped"
                );
                continue;
            }
            Ok(CappedLine::Eof) | Err(_) => break,
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(resp) = handle_mcp_request(&req, cfg) {
            let _ = writeln!(out, "{resp}");
            let _ = out.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_list_shape_and_membership() {
        let cfg = Config::for_tests();
        let resp = handle_request(
            &cfg,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}),
        )
        .unwrap();
        let tools = resp["result"]["tools"].as_array().unwrap();
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        for expected in [
            "calculate_full_chart",
            "get_complete_chart",
            "evaluate_muhurtha",
            "get_dasha_periods",
            "calculate_transits",
            "get_panchanga",
            "match_compatibility",
            "get_sphutas",
            "get_doshas",
            "get_argala",
            "get_yogas",
            "get_bhava_chalit_chart",
            "get_longevity_classification",
            "get_strengths",
            "get_annual_dasha",
            "get_tajaka_annual_chart",
            "get_next_eclipse",
            "list_eclipses",
            "search_city",
            // extension tools (beyond hosted parity)
            "get_exact_rise_set",
            "get_sign_entries",
            "get_panchanga_windows",
            "get_nakshatra_pada",
            "get_vratha_observances",
            "get_vratha_festivals",
            "get_tithi_pravesha",
            "get_nakshatra_dates",
            "get_sankalpa_mantra",
            "get_conjunctions",
            "get_pancha_pakshi",
            "get_surya_siddhanta_positions",
            "get_surya_siddhanta_panchanga",
            "get_bhava_spans",
            "get_graha_arudhas",
            "get_stronger_rasi",
            "get_arudha_varga",
            "get_ashtakavarga_options",
            "get_dasha_applicability",
            "get_sudarsana",
            "get_exact_sphutas",
            "get_upagrahas_exact",
            "get_gulika_exact",
            "get_classical_yogas",
            "get_raja_yogas",
            "get_eclipse_magnitude",
            "get_khanda_ahargana",
        ] {
            assert!(
                names.contains(&expected),
                "missing tool {expected}: {names:?}"
            );
        }
        for t in tools {
            assert!(t["inputSchema"].is_object(), "tool without schema: {t}");
        }
    }

    #[test]
    fn initialize_and_ping() {
        let cfg = Config::for_tests();
        let init = handle_request(
            &cfg,
            &json!({"jsonrpc": "2.0", "id": 7, "method": "initialize", "params": {}}),
        )
        .unwrap();
        assert_eq!(init["id"], 7);
        assert_eq!(init["result"]["serverInfo"]["name"], "jyotish-api");
        let ping =
            handle_request(&cfg, &json!({"jsonrpc": "2.0", "id": 8, "method": "ping"})).unwrap();
        assert_eq!(ping["id"], 8);
        // Notifications (no `id`) never receive a response — including
        // known methods such as initialize/tools/list.
        assert!(handle_request(
            &cfg,
            &json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
        )
        .is_none());
        assert!(handle_request(&cfg, &json!({"jsonrpc": "2.0", "method": "tools/list"})).is_none());
        assert!(handle_request(
            &cfg,
            &json!({"jsonrpc": "2.0", "method": "tools/call",
                    "params": {"name": "get_panchanga", "arguments": {}}})
        )
        .is_none());
        // Unknown method with id: JSON-RPC error.
        let unknown = handle_request(
            &cfg,
            &json!({"jsonrpc": "2.0", "id": 9, "method": "bogus/method"}),
        )
        .unwrap();
        assert_eq!(unknown["error"]["code"], -32601);
    }

    #[test]
    fn handle_mcp_request_matches_handle_request() {
        // The shared pure core used by both stdio and HTTP transports.
        let cfg = Config::for_tests();
        let req = json!({"jsonrpc": "2.0", "id": 5, "method": "ping"});
        assert_eq!(handle_mcp_request(&req, &cfg), handle_request(&cfg, &req));
        let notif = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        assert!(handle_mcp_request(&notif, &cfg).is_none());
    }

    #[test]
    fn stdio_line_cap() {
        use std::io::Cursor;
        // Normal line.
        let mut ok = Cursor::new(b"{\"a\":1}\n".to_vec());
        match read_line_capped(&mut ok, 1024).unwrap() {
            CappedLine::Line(s) => assert_eq!(s, "{\"a\":1}"),
            _ => panic!("expected a normal line"),
        }
        // Oversized line is discarded, and the next line still parses
        // (stream stays aligned).
        let mut big = Cursor::new([vec![b'x'; 2048], b"\n{\"ok\":true}\n".to_vec()].concat());
        assert!(matches!(
            read_line_capped(&mut big, 1024).unwrap(),
            CappedLine::TooLong
        ));
        match read_line_capped(&mut big, 1024).unwrap() {
            CappedLine::Line(s) => assert_eq!(s, "{\"ok\":true}"),
            _ => panic!("expected the line after the oversized one"),
        }
        // EOF.
        let mut empty = Cursor::new(Vec::new());
        assert!(matches!(
            read_line_capped(&mut empty, 1024).unwrap(),
            CappedLine::Eof
        ));
    }

    #[test]
    fn unknown_tool_is_error_result() {
        let cfg = Config::for_tests();
        let resp = handle_request(
            &cfg,
            &json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
                    "params": {"name": "does_not_exist", "arguments": {}}}),
        )
        .unwrap();
        assert_eq!(resp["result"]["isError"], true);
    }
    #[test]
    fn mc_bug22_search_city_schema_and_city_alias_contract() {
        let defs = tool_defs();
        let tools = defs.as_array().unwrap();
        let search = tools
            .iter()
            .find(|t| t["name"] == "search_city")
            .expect("search_city tool");
        let props = search["inputSchema"]["properties"].as_object().unwrap();
        assert!(props.contains_key("query"), "hosted parameter name missing");
        assert!(props.contains_key("q"), "legacy alias missing");
        let required = search["inputSchema"]["required"].as_array().unwrap();
        assert!(required.iter().any(|v| v == "query"));
        // Dasha tool schema advertises default level 3 and depth max 3.
        let dasha = tools
            .iter()
            .find(|t| t["name"] == "get_dasha_periods")
            .unwrap();
        let dprops = dasha["inputSchema"]["properties"].as_object().unwrap();
        assert_eq!(dprops["level"]["default"], 3);
        assert_eq!(dprops["depth"]["maximum"], 3);
        assert!(dprops["profile"]["properties"]
            .as_object()
            .unwrap()
            .contains_key("dasha_start"));
    }

    #[test]
    fn mc_bug23_list_eclipses_validates_year_without_truncation() {
        let cfg = Config::for_tests();
        let err = call_tool(
            &cfg,
            "list_eclipses",
            &json!({
                "year": 4_294_969_096u64,
                "latitude": 28.6139, "longitude": 77.209,
                "timezone_offset_hours": 5.5
            }),
        )
        .unwrap_err();
        assert_eq!(err.status_code(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);
        assert!(err.detail().contains("year"), "{}", err.detail());

        let err = call_tool(
            &cfg,
            "list_eclipses",
            &json!({
                "year": 1700,
                "latitude": 28.6139, "longitude": 77.209,
                "timezone_offset_hours": 5.5
            }),
        )
        .unwrap_err();
        assert_eq!(err.status_code(), axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    }

    #[test]
    fn mcp_default_dasha_level_is_3() {
        let cfg = Config::for_tests();
        let out = call_tool(
            &cfg,
            "get_dasha_periods",
            &json!({
                "birth_data": {
                    "date": "01/01/1990", "time": "12:34", "city": "Delhi",
                    "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5
                }
            }),
        )
        .expect("default MCP dasha");
        assert_eq!(out["depth"], 3);
        assert!(out["periods"][0]["antardashas"][0]["pratyantardashas"].is_array());
    }

    #[test]
    fn concurrent_mcp_profiles_never_mix() {
        let cfg = Config::for_tests();
        let births = [
            json!({"date": "01/01/1990", "time": "12:34", "lat": 28.6139, "lon": 77.209, "timezone_offset_hours": 5.5}),
            json!({"date": "29/02/2000", "time": "23:59", "lat": 19.076, "lon": 72.8777, "timezone_offset_hours": 5.5}),
        ];
        let profiles = [
            json!({"ayanamsa": "Lahiri", "node_type": "Mean"}),
            json!({"ayanamsa": "Raman", "node_type": "Mean"}),
            json!({"ayanamsa": "KP", "node_type": "True"}),
        ];
        let mut jobs: Vec<(Value, Value)> = Vec::new();
        for birth in &births {
            for profile in &profiles {
                let args = json!({
                    "birth_data": birth,
                    "profile": profile,
                    "modules": ["core"]
                });
                let baseline = call_tool(&cfg, "calculate_full_chart", &args).expect("baseline");
                jobs.push((args, baseline));
            }
        }
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for _ in 0..3 {
                for (args, expected) in &jobs {
                    let cfg = &cfg;
                    let args = args.clone();
                    let expected = expected.clone();
                    handles.push(scope.spawn(move || {
                        let got = call_tool(cfg, "calculate_full_chart", &args)
                            .expect("concurrent MCP call");
                        assert_eq!(got, expected, "mixed MCP response for {args}");
                    }));
                }
            }
            for h in handles {
                h.join().unwrap();
            }
        });
    }
}
