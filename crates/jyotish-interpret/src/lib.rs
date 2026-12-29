// SPDX-License-Identifier: AGPL-3.0-or-later
//! Deterministic classical Parashari / BPHS interpretation engine.
//!
//! Shared across REST, MCP, Web WASM, Desktop and Android FFI so every platform
//! renders consistent, rule-grounded explanations with zero duplication.
//!
//! Every explanation is composed dynamically from the actual calculated
//! planet, sign, house, dignity, motion/combustion, Shadbala strength, active
//! divisional chart (varga), yoga rule, dosha status, house-lord placement, or
//! dasha lord.
//!
//! Classical reference data in `data/classical_interpretations.json` is adapted
//! from PyJHora's English language resources (AGPL-3.0) and VedAstro sign
//! metadata (MIT); see `NOTICE` / `data/README.md` for attribution.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

/// Sign metadata used for classical rulership and elemental flavor.
#[derive(Debug, Clone, Copy)]
struct SignInfo {
    full: &'static str,
    abbr: &'static str,
    lord: &'static str,
    element: &'static str,
    quality: &'static str,
    flavor: &'static str,
}

const SIGNS: [SignInfo; 12] = [
    SignInfo { full: "Aries", abbr: "Ar", lord: "Mars", element: "Fire", quality: "Movable", flavor: "bold, initiating, and action-driven" },
    SignInfo { full: "Taurus", abbr: "Ta", lord: "Venus", element: "Earth", quality: "Fixed", flavor: "steady, patient, and resource-focused" },
    SignInfo { full: "Gemini", abbr: "Ge", lord: "Mercury", element: "Air", quality: "Dual", flavor: "curious, analytical, and communicative" },
    SignInfo { full: "Cancer", abbr: "Cn", lord: "Moon", element: "Water", quality: "Movable", flavor: "protective, intuitive, and emotionally attuned" },
    SignInfo { full: "Leo", abbr: "Le", lord: "Sun", element: "Fire", quality: "Fixed", flavor: "expressive, dignified, and leadership-oriented" },
    SignInfo { full: "Virgo", abbr: "Vi", lord: "Mercury", element: "Earth", quality: "Dual", flavor: "observant, methodical, and service-minded" },
    SignInfo { full: "Libra", abbr: "Li", lord: "Venus", element: "Air", quality: "Movable", flavor: "diplomatic, balanced, and partnership-oriented" },
    SignInfo { full: "Scorpio", abbr: "Sc", lord: "Mars", element: "Water", quality: "Fixed", flavor: "intense, investigative, and deeply resilient" },
    SignInfo { full: "Sagittarius", abbr: "Sg", lord: "Jupiter", element: "Fire", quality: "Dual", flavor: "principled, optimistic, and wisdom-seeking" },
    SignInfo { full: "Capricorn", abbr: "Cp", lord: "Saturn", element: "Earth", quality: "Movable", flavor: "disciplined, structured, and goal-oriented" },
    SignInfo { full: "Aquarius", abbr: "Aq", lord: "Saturn", element: "Air", quality: "Fixed", flavor: "independent, systematic, and collective-minded" },
    SignInfo { full: "Pisces", abbr: "Pi", lord: "Jupiter", element: "Water", quality: "Dual", flavor: "empathetic, contemplative, and imaginative" },
];

struct ClassicalData {
    raw: Value,
    yoga_keys: HashMap<String, String>,
}

fn canonical_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn classical_data() -> &'static ClassicalData {
    static DATA: OnceLock<ClassicalData> = OnceLock::new();
    DATA.get_or_init(|| {
        let raw: Value = serde_json::from_str(include_str!(
            "../data/classical_interpretations.json"
        ))
        .unwrap_or(Value::Null);
        let mut yoga_keys = HashMap::new();
        if let Some(map) = raw.get("yogas").and_then(Value::as_object) {
            for key in map.keys() {
                yoga_keys.insert(canonical_key(key), key.clone());
            }
        }
        ClassicalData { raw, yoga_keys }
    })
}

fn find_sign(name: &str) -> Option<&'static SignInfo> {
    let key = name.trim();
    SIGNS
        .iter()
        .find(|s| s.full.eq_ignore_ascii_case(key) || s.abbr.eq_ignore_ascii_case(key))
}

fn sign_index_1based(sign: &str) -> Option<usize> {
    let key = sign.trim();
    SIGNS
        .iter()
        .position(|s| s.full.eq_ignore_ascii_case(key) || s.abbr.eq_ignore_ascii_case(key))
        .map(|i| i + 1)
}

fn normalize_planet(name: &str) -> Option<&'static str> {
    match name.trim().to_ascii_lowercase().as_str() {
        "sun" | "surya" | "soorya" => Some("Sun"),
        "moon" | "chandra" | "chandran" => Some("Moon"),
        "mars" | "mangala" | "kuja" | "angaraka" => Some("Mars"),
        "mercury" | "budha" | "budhan" => Some("Mercury"),
        "jupiter" | "guru" | "brihaspati" => Some("Jupiter"),
        "venus" | "shukra" | "sukra" => Some("Venus"),
        "saturn" | "shani" | "sani" => Some("Saturn"),
        "rahu" => Some("Rahu"),
        "ketu" => Some("Ketu"),
        _ => None,
    }
}

/// Natural karakatva (signification) of each graha.
pub fn planet_karakatva(planet: &str) -> &'static str {
    match normalize_planet(planet) {
        Some("Sun") => "soul, vitality, confidence, authority, and father",
        Some("Moon") => "mind, emotions, comfort, intuition, and mother",
        Some("Mars") => "energy, courage, drive, siblings, and decisive action",
        Some("Mercury") => "intellect, speech, learning, commerce, and analysis",
        Some("Jupiter") => "wisdom, dharma, fortune, teachers, children, and expansion",
        Some("Venus") => "relationships, harmony, aesthetics, comfort, and prosperity",
        Some("Saturn") => "discipline, longevity, karma, patience, work, and lasting structure",
        Some("Rahu") => "worldly ambition, unconventional paths, innovation, and intense desires",
        Some("Ketu") => "detachment, spiritual insight, research, and innate past-life skill",
        _ => "chart significations associated with this body",
    }
}

fn natural_benefic(planet: &str) -> bool {
    matches!(
        normalize_planet(planet),
        Some("Jupiter") | Some("Venus") | Some("Mercury") | Some("Moon")
    )
}

/// Classical meaning of a divisional chart (varga) under BPHS.
pub fn varga_principle(varga: &str) -> &'static str {
    match varga.trim().to_ascii_uppercase().as_str() {
        "D1" => "Rasi (D1): root chart showing body, vitality, temperament, and the physical foundation of all karma.",
        "D2" => "Hora (D2): wealth accumulation, family resources, and financial sustenance.",
        "D3" => "Drekkana (D3): siblings, courage, initiative, and self-effort (BPHS 1st/5th/9th trine rule).",
        "D4" => "Chaturthamsa (D4): fixed property, home, vehicles, and inner contentment.",
        "D5" => "Panchamsa (D5): authority, fame, followers, and Purva Punya (past merit).",
        "D6" => "Shashthamsa (D6): health resilience, debts, litigation, and daily obstacles.",
        "D7" => "Saptamsa (D7): children, lineage, fertility, and creative legacy.",
        "D8" => "Ashtamsa (D8): longevity, sudden transformations, and unearned wealth/inheritance.",
        "D9" => "Navamsa (D9): dharma, marriage/partnership, and true inner strength of every planet.",
        "D10" => "Dasamsa (D10): karma in society — career, profession, public status, and achievements.",
        "D11" => "Rudramsa (D11): gains, income potential, victories, and sudden shifts.",
        "D12" => "Dwadasamsa (D12): parents, ancestors, inherited traits, and family roots.",
        "D16" => "Shodasamsa (D16): conveyances, luxuries, comforts, and mental ease.",
        "D20" => "Vimsamsa (D20): spiritual inclination, devotion (bhakti), mantra, and sadhana.",
        "D24" => "Chaturvimsamsa (D24): formal education, learning, memory, and scholarship.",
        "D27" => "Saptavimsamsa (D27): physical stamina, mental endurance, and core strengths.",
        "D30" => "Trimsamsa (D30): arishtas, karmic trials, weaknesses, and subtle health patterns.",
        "D40" => "Khavedamsa (D40): auspicious and challenging legacy from the maternal line.",
        "D45" => "Akshavedamsa (D45): moral conduct, character, and refined paternal heritage.",
        "D60" => "Shastiamsa (D60): subtle past-life karma (Sanchita) and fine birth-time differentiation.",
        "D81" => "Navanavamsa (D81): 9th harmonic of D9 — subtle dharma and rectification.",
        "D108" => "Ashtottaramsa (D108): 12th harmonic of D9 (108 padas) — refined soul synthesis.",
        "D144" => "Dwadasa-Dwadasamsa (D144): 12th harmonic of D12 — micro-level ancestral karma.",
        "D150" => "Nadiamsa (D150): ultra-fine 0°12' division used in Nadi astrology and rectification.",
        _ => "Divisional chart (Varga) refining a specific domain under classical Parashari rules.",
    }
}

/// Classical house meaning **adapted to the active divisional chart**.
pub fn house_meaning_for_varga(varga: &str, house: u8) -> &'static str {
    let v = varga.trim().to_ascii_uppercase();
    match (v.as_str(), house) {
        // D2 Hora (Wealth)
        ("D2", 1) => "personal earning drive and financial self-image",
        ("D2", 2) => "accumulated savings, family wealth, and value of speech",
        ("D2", 7) => "financial partnerships and money via spouse or clients",
        ("D2", 11) => "cash flow, income gains, and wealth networks",
        // D9 Navamsa (Dharma & Marriage)
        ("D9", 1) => "inner dharma, core character, and post-30 direction",
        ("D9", 4) => "emotional harmony and inner peace within married life",
        ("D9", 5) => "devotion, creative merit, and harmony with children",
        ("D9", 7) => "spouse's nature, marriage bond, and long-term partnership",
        ("D9", 9) => "higher dharma, spiritual mentors, and maturing fortune",
        ("D9", 10) => "dharmic vocation and righteous contribution in society",
        // D10 Dasamsa (Career)
        ("D10", 1) => "professional identity, initiative, and public presence",
        ("D10", 2) => "income from work, business assets, and professional speech",
        ("D10", 3) => "skills, enterprise, marketing, and work-related courage",
        ("D10", 4) => "work environment, office base, and job satisfaction",
        ("D10", 6) => "service role, daily execution, competition, and colleagues",
        ("D10", 7) => "clients, business partnerships, trade, and public dealings",
        ("D10", 9) => "mentors, higher qualifications, ethics, and career fortune",
        ("D10", 10) => "peak career status, leadership, authority, and reputation",
        ("D10", 11) => "promotions, revenue gains, awards, and professional network",
        ("D10", 12) => "foreign work, remote roles, research, or behind-the-scenes work",
        // D7 Saptamsa (Progeny)
        ("D7", 1) => "creative nature and approach to parenting",
        ("D7", 5) => "first child, creative fruits, and joy from progeny",
        ("D7", 7) => "second child and partnership in raising a family",
        ("D7", 9) => "lineage continuity, blessings, and third child",
        // D12 Dwadasamsa (Parents/Ancestors)
        ("D12", 1) => "traits inherited directly from the family line",
        ("D12", 4) => "mother's nature, support, and maternal heritage",
        ("D12", 9) => "father's nature, values, and paternal heritage",
        // D24 Siddhamsa (Education)
        ("D24", 1) => "learning style, curiosity, and academic focus",
        ("D24", 4) => "foundational education, memory, and study environment",
        ("D24", 5) => "intelligence, exams, and applied analytical skill",
        ("D24", 9) => "higher education, research, and teachers",
        // D3 Drekkana
        ("D3", 3) => "courage, initiative, siblings, and self-effort in the D3 domain",
        ("D3", 7) => "partnerships and negotiations within siblings/courage matters",
        // Classical D1 baseline (and general fallback for other vargas)
        (_, 1) => "self, physical vitality, temperament, and life direction",
        (_, 2) => "wealth, savings, family environment, values, and speech",
        (_, 3) => "courage, self-effort, siblings, communication, and short travel",
        (_, 4) => "home, mother, emotional peace, property, and vehicles",
        (_, 5) => "intellect, creativity, education, children, and Purva Punya",
        (_, 6) => "daily routine, service, health habits, debts, and overcoming obstacles",
        (_, 7) => "marriage, close partnerships, business partners, and public dealings",
        (_, 8) => "longevity, transformation, shared finances, research, and resilience",
        (_, 9) => "dharma, fortune, higher learning, mentors, long journeys, and father",
        (_, 10) => "career, public reputation, authority, and karmic action in society",
        (_, 11) => "gains, income, friendships, community, and fulfilled aspirations",
        (_, 12) => "expenses, solitude, foreign connections, imagination, and liberation",
        _ => "life area governed by this house",
    }
}

/// Classical house category (Kendra / Trikona / Dusthana / Upachaya).
pub fn house_category(house: u8) -> &'static str {
    match house {
        1 => "Kendra & Trikona (Lagna)",
        4 | 7 | 10 => "Kendra (pillar of action)",
        5 | 9 => "Trikona (pillar of fortune/dharma)",
        2 => "Maraka / Wealth (Dhana)",
        3 => "Upachaya (growth with effort)",
        6 => "Dusthana & Upachaya (challenge + growth)",
        8 | 12 => "Dusthana (transformation/release)",
        11 => "Upachaya (gains & growth)",
        _ => "General Bhava",
    }
}

/// General caution attached to the classical reference dataset.
pub fn general_caution() -> &'static str {
    classical_data()
        .raw
        .pointer("/_meta/caution")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty())
        .unwrap_or(
            "Classical reference excerpts are general tendencies; actual results depend on planetary dignity, strength, aspects, divisional charts and dasha. Treat them as educational guidance, not verdicts.",
        )
}

/// JSON map of classical sign metadata (from VedAstro MIT data, normalized keys).
pub fn sign_properties_json() -> Value {
    classical_data()
        .raw
        .get("sign_properties")
        .cloned()
        .unwrap_or(Value::Null)
}

/// Structured classical sign traits used inside planet/house interpretations.
#[derive(Debug, Clone, Serialize)]
pub struct SignTraits {
    pub sign: String,
    pub element: String,
    pub quality: String,
    pub lord: String,
    pub guna: String,
    pub constitution: String,
    pub direction: String,
    pub symbol: String,
    pub body_part: String,
    pub purushartha: String,
    pub positive_trait: String,
    pub growth_area: String,
}

pub fn sign_traits(sign: &str) -> Option<SignTraits> {
    let info = find_sign(sign)?;
    let data = classical_data();
    let props = data
        .raw
        .get("sign_properties")?
        .get(info.full)?
        .as_object()?;
    let get = |key: &str| {
        props
            .get(key)
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string()
    };
    Some(SignTraits {
        sign: info.full.to_string(),
        element: props
            .get("element")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| info.element.to_string()),
        quality: props
            .get("quality")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| info.quality.to_string()),
        lord: props
            .get("lord")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| info.lord.to_string()),
        guna: get("guna"),
        constitution: get("constitution"),
        direction: get("direction"),
        symbol: get("symbol"),
        body_part: get("body_part"),
        purushartha: get("purushartha"),
        positive_trait: get("positive_trait"),
        growth_area: get("growth_area"),
    })
}

/// A labelled chart factor backing a UI interpretation card.
#[derive(Debug, Clone, Serialize)]
pub struct InterpretationFactor {
    pub label: String,
    pub value: String,
}

impl InterpretationFactor {
    fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
        }
    }
}

/// Card-ready structure consumed directly by web, desktop and Android UI.
#[derive(Debug, Clone, Serialize)]
pub struct InterpretationCard {
    pub summary_short: String,
    pub themes: Vec<String>,
    pub factors: Vec<InterpretationFactor>,
    pub status_label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub classical_reference: Option<String>,
    pub caution: String,
}

const CARD_CAUTION: &str =
    "General classical tendency — judge with the full chart, aspects, strength, varga and dasha.";

fn card_caution() -> String {
    CARD_CAUTION.to_string()
}

/// Short, UI-friendly theme label for a house.
pub fn house_theme(house: u8) -> &'static str {
    match house.clamp(1, 12) {
        1 => "Self & Vitality",
        2 => "Wealth & Family",
        3 => "Courage & Siblings",
        4 => "Home & Mother",
        5 => "Intellect & Creativity",
        6 => "Service & Health",
        7 => "Partnerships & Marriage",
        8 => "Transformation & Longevity",
        9 => "Dharma & Fortune",
        10 => "Career & Status",
        11 => "Gains & Community",
        _ => "Expansion & Liberation",
    }
}

fn clip_card_text(text: &str, max_chars: usize) -> String {
    let cleaned = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.chars().count() <= max_chars {
        return cleaned;
    }
    let mut out: String = cleaned
        .chars()
        .take(max_chars.saturating_sub(1))
        .collect();
    out = out.trim_end().to_string();
    out.push('…');
    out
}

fn first_sentence(text: &str, max_chars: usize) -> String {
    let cleaned = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if cleaned.is_empty() {
        return String::new();
    }
    let head = cleaned
        .find(". ")
        .map(|idx| &cleaned[..=idx])
        .unwrap_or(cleaned.as_str());
    clip_card_text(head, max_chars)
}

fn push_theme(themes: &mut Vec<String>, item: impl Into<String>) {
    let raw = item.into();
    let theme = raw.trim();
    if theme.is_empty() || themes.len() >= 10 {
        return;
    }
    if !themes
        .iter()
        .any(|existing| existing.eq_ignore_ascii_case(theme))
    {
        themes.push(theme.to_string());
    }
}

fn display_dignity(raw: &str) -> String {
    let lower = raw.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return String::new();
    }
    if lower.contains("exalt") {
        "Exalted".into()
    } else if lower.contains("debilit") {
        "Debilitated".into()
    } else if lower.contains("mool") || lower.contains("mula") {
        "Moolatrikona".into()
    } else if lower.contains("own") || lower.contains("swa") {
        "Own Sign".into()
    } else if lower.contains("friend") {
        "Friend".into()
    } else if lower.contains("enemy") {
        "Enemy".into()
    } else if lower.contains("neutral") {
        "Neutral".into()
    } else {
        raw.trim().to_string()
    }
}

fn strength_short_label(ratio: f64) -> &'static str {
    if ratio >= 1.25 {
        "Strong"
    } else if ratio >= 0.95 {
        "Adequate"
    } else {
        "Developing"
    }
}

fn strength_sentence(ratio: f64) -> String {
    if ratio >= 1.25 {
        format!("Shadbala is strong ({ratio:.2}× required), supporting delivery.")
    } else if ratio >= 0.95 {
        format!("Shadbala is adequate ({ratio:.2}× required).")
    } else {
        format!(
            "Shadbala is below the classical requirement ({ratio:.2}×), so results mature through effort and support."
        )
    }
}

fn dignity_card_status(dignity: Option<&str>, ratio: Option<f64>) -> String {
    let lower = dignity.unwrap_or("").trim().to_ascii_lowercase();
    let valid_ratio = ratio.filter(|r| r.is_finite() && *r > 0.0);
    let strong_ratio = valid_ratio.map(|r| r >= 1.25).unwrap_or(false);
    let low_ratio = valid_ratio.map(|r| r < 0.95).unwrap_or(false);
    if lower.contains("exalt") {
        "Exalted placement".into()
    } else if lower.contains("debilit") {
        if strong_ratio {
            "Debilitated but strengthened".into()
        } else {
            "Challenging placement".into()
        }
    } else if lower.contains("own") || lower.contains("mool") || lower.contains("swa") {
        "Strong dignity placement".into()
    } else if strong_ratio {
        "Strong placement".into()
    } else if low_ratio {
        "Developing placement".into()
    } else if lower.contains("enemy") {
        "Needs conscious balance".into()
    } else if lower.is_empty() && valid_ratio.is_none() {
        "Chart placement".into()
    } else {
        "Balanced placement".into()
    }
}

fn dignity_sentence(dignity: &str, ratio: Option<f64>) -> Option<String> {
    let raw = dignity.trim();
    let valid_ratio = ratio.filter(|r| r.is_finite() && *r > 0.0);
    if raw.is_empty() && valid_ratio.is_none() {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    if !raw.is_empty() {
        let lower = raw.to_ascii_lowercase();
        parts.push(if lower.contains("exalt") {
            "Exalted dignity gives this placement clear strength.".to_string()
        } else if lower.contains("debilit") {
            "Debilitated dignity asks for patience and support; check Neecha Bhanga and dasha.".to_string()
        } else if lower.contains("own") || lower.contains("mool") || lower.contains("swa") {
            "Own-sign dignity makes its expression self-reliant and steady.".to_string()
        } else if lower.contains("friend") {
            "Friendly dignity gives supportive expression.".to_string()
        } else if lower.contains("enemy") {
            "Inimical dignity asks for conscious balance with the sign lord's priorities.".to_string()
        } else if lower.contains("neutral") {
            "Neutral dignity keeps results mixed, shaped by aspects and dasha.".to_string()
        } else {
            format!("Dignity: {}.", display_dignity(raw))
        });
    }
    if let Some(r) = valid_ratio {
        parts.push(strength_sentence(r));
    }
    Some(parts.join(" "))
}

fn sign_factor_value(traits: &SignTraits) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !traits.element.is_empty() {
        parts.push(traits.element.clone());
    }
    if !traits.quality.is_empty() {
        parts.push(traits.quality.clone());
    }
    if !traits.lord.is_empty() {
        parts.push(format!("lord {}", traits.lord));
    }
    if !traits.guna.is_empty() {
        parts.push(format!("guna {}", traits.guna));
    }
    if !traits.purushartha.is_empty() {
        parts.push(format!("purushartha {}", traits.purushartha));
    }
    parts.join(" · ")
}

fn sign_traits_sentence(traits: &Option<SignTraits>) -> Option<String> {
    let t = traits.as_ref()?;
    let positive = t.positive_trait.trim().trim_end_matches('.');
    let growth = t.growth_area.trim().trim_end_matches('.');
    if positive.is_empty() && growth.is_empty() {
        return None;
    }
    Some(match (positive.is_empty(), growth.is_empty()) {
        (false, false) => format!("Sign strengths: {positive}; watch: {growth}."),
        (false, true) => format!("Sign strengths: {positive}."),
        (true, false) => format!("Growth area: {growth}."),
        (true, true) => return None,
    })
}

fn push_sign_themes(themes: &mut Vec<String>, traits: &Option<SignTraits>) {
    let Some(t) = traits.as_ref() else { return };
    if !t.element.is_empty() {
        push_theme(themes, format!("{} sign", t.element));
    }
    if !t.quality.is_empty() {
        push_theme(themes, t.quality.clone());
    }
    if !t.guna.is_empty() {
        push_theme(themes, t.guna.clone());
    }
    if !t.purushartha.is_empty() {
        push_theme(themes, t.purushartha.clone());
    }
}

fn lookup_planet_in_house(planet: &str, house: u8) -> Option<&'static str> {
    let p = normalize_planet(planet)?;
    if !(1..=12).contains(&house) {
        return None;
    }
    let hs = house.to_string();
    let data = classical_data();
    let text = data
        .raw
        .get("planets_in_houses")?
        .get(hs.as_str())?
        .get(p)?
        .as_str()?
        .trim();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn lookup_house_lord(house: u8, lord_house: u8) -> Option<&'static str> {
    if !(1..=12).contains(&house) || !(1..=12).contains(&lord_house) {
        return None;
    }
    let hs = house.to_string();
    let data = classical_data();
    let arr = data
        .raw
        .get("house_lords")?
        .get(hs.as_str())?
        .as_array()?;
    let text = arr.get((lord_house - 1) as usize)?.as_str()?.trim();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

/// Classical Moon-sign (Janma Rasi) general tendencies with sections.
pub fn moon_sign_interpretation(sign: &str) -> Option<Value> {
    let idx = sign_index_1based(sign)?;
    let data = classical_data();
    let key = idx.to_string();
    let mut obj = data
        .raw
        .get("janma_rasi")?
        .get(key.as_str())?
        .as_object()?
        .clone();
    let sign_full = SIGNS[idx - 1].full;
    obj.insert("sign".into(), json!(sign_full));
    obj.insert(
        "source".into(),
        json!("Classical Janma Rasi general tendencies (PyJHora language resource)"),
    );

    let traits = sign_traits(sign_full);
    let sections = obj
        .get("sections")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let summary_source = sections
        .iter()
        .find(|sec| {
            sec.get("heading")
                .and_then(Value::as_str)
                .map(|h| h.to_ascii_lowercase().contains("mental"))
                .unwrap_or(false)
        })
        .or_else(|| {
            sections.iter().find(|sec| {
                sec.get("heading")
                    .and_then(Value::as_str)
                    .map(|h| h.to_ascii_lowercase().contains("general"))
                    .unwrap_or(false)
            })
        })
        .or_else(|| sections.first())
        .and_then(|sec| sec.get("text").and_then(Value::as_str))
        .unwrap_or("");
    let summary_short = if summary_source.trim().is_empty() {
        format!("Moon in {sign_full} sets the Janma Rasi, colouring emotional habits and receptivity.")
    } else {
        format!(
            "Moon in {sign_full} — {}",
            clip_card_text(summary_source.trim(), 230)
        )
    };

    let mut themes: Vec<String> = vec!["Janma Rasi".into(), format!("Moon in {sign_full}")];
    push_sign_themes(&mut themes, &traits);
    let mut factors = vec![InterpretationFactor::new("Moon sign", sign_full)];
    if let Some(t) = &traits {
        let sign_quality = sign_factor_value(t);
        if !sign_quality.is_empty() {
            factors.push(InterpretationFactor::new("Sign qualities", sign_quality));
        }
        if !t.positive_trait.trim().is_empty() {
            factors.push(InterpretationFactor::new("Positive traits", t.positive_trait.clone()));
        }
        if !t.growth_area.trim().is_empty() {
            factors.push(InterpretationFactor::new("Growth area", t.growth_area.clone()));
        }
    }
    let card = InterpretationCard {
        summary_short,
        themes,
        factors,
        status_label: format!("Moon in {sign_full}"),
        classical_reference: None,
        caution: card_caution(),
    };
    if let Ok(card_value) = serde_json::to_value(card) {
        obj.insert("card".into(), card_value);
    }
    Some(Value::Object(obj))
}

/// Structured input for explaining a single planet placement.
#[derive(Debug, Clone, Deserialize)]
pub struct PlanetPlacementInput {
    pub planet: String,
    pub sign: String,
    pub house: u8,
    #[serde(default)]
    pub varga: Option<String>,
    #[serde(default)]
    pub dignity: Option<String>,
    #[serde(default)]
    pub retrograde: bool,
    #[serde(default)]
    pub combust: bool,
    #[serde(default)]
    pub nakshatra: Option<String>,
    #[serde(default)]
    pub pada: Option<u8>,
    /// Shadbala strength ratio (1.0 = classical required strength) when known.
    #[serde(default)]
    pub strength_ratio: Option<f64>,
    /// Other planets sharing the same house/sign (conjunction context).
    #[serde(default)]
    pub conjunct_planets: Vec<String>,
    /// Lord of the occupied house and where that lord sits (D1 context).
    #[serde(default)]
    pub house_lord: Option<String>,
    #[serde(default)]
    pub house_lord_house: Option<u8>,
}

/// Dynamic explanation for a single planet placement.
#[derive(Debug, Clone, Serialize)]
pub struct PlanetInterpretation {
    pub planet: String,
    pub varga: String,
    pub sign: String,
    pub house: u8,
    pub house_category: &'static str,
    pub headline: String,
    pub summary: String,
    pub modifiers: Vec<String>,
    pub card: InterpretationCard,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub classical_house_reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sign_traits: Option<SignTraits>,
}

fn dignity_note(dignity: &str, sign_label: &str, karaka: &str) -> Option<String> {
    let d = dignity.trim();
    if d.is_empty() {
        return None;
    }
    let dl = d.to_ascii_lowercase();
    if dl.contains("exalt") {
        Some(format!(
            "Exalted ({d}): expresses {karaka} with clarity and strength in {sign_label}."
        ))
    } else if dl.contains("own") || dl.contains("moolatrikona") || dl.contains("swakshetra") {
        Some(format!(
            "Strong dignity ({d}): self-reliant, steady expression in {sign_label}."
        ))
    } else if dl.contains("debilit") {
        Some(format!(
            "Debilitated ({d}): results mature through patience and learning; check any Neecha Bhanga cancellation."
        ))
    } else if dl.contains("friend") {
        Some(format!(
            "Friendly sign ({d}): supportive environment from the sign lord."
        ))
    } else if dl.contains("enemy") {
        Some(format!(
            "Inimical sign ({d}): requires conscious balance with the sign lord's themes."
        ))
    } else if dl.contains("neutral") {
        Some(format!("Neutral dignity ({d}): mixed results moderated by aspects and dasha."))
    } else {
        Some(format!("Dignity: {d}."))
    }
}

fn strength_note(ratio: f64) -> String {
    if ratio >= 1.25 {
        format!("Strong Shadbala ({ratio:.2}x required): can express this placement with confidence and stamina.")
    } else if ratio >= 0.95 {
        format!("Adequate Shadbala ({ratio:.2}x required): delivers steadily when supported by dasha and aspects.")
    } else {
        format!("Below required Shadbala ({ratio:.2}x required): results mature through effort, support and conscious cultivation.")
    }
}

/// Compose a truthful, rule-based interpretation for a planet in a given varga/sign/house.
pub fn interpret_planet(input: &PlanetPlacementInput) -> PlanetInterpretation {
    let varga = input.varga.as_deref().unwrap_or("D1").to_ascii_uppercase();
    let sign_info = find_sign(&input.sign);
    let sign_label = sign_info.map(|s| s.full).unwrap_or(input.sign.as_str());
    let karaka = planet_karakatva(&input.planet);
    let house = input.house.clamp(1, 12);
    let h_mean = house_meaning_for_varga(&varga, house);
    let h_cat = house_category(house);
    let traits = sign_traits(&input.sign);

    let mut modifiers = Vec::new();
    if let Some(d) = input.dignity.as_deref() {
        if let Some(note) = dignity_note(d, sign_label, karaka) {
            modifiers.push(note);
        }
    }
    if let Some(ratio) = input.strength_ratio.filter(|r| r.is_finite() && *r > 0.0) {
        modifiers.push(strength_note(ratio));
    }
    if !input.conjunct_planets.is_empty() {
        let mut parts: Vec<String> = Vec::new();
        for name in &input.conjunct_planets {
            let label = normalize_planet(name).unwrap_or(name.as_str());
            let nature = if natural_benefic(label) { "natural benefic" } else { "natural malefic" };
            parts.push(format!("{label} ({nature})"));
        }
        modifiers.push(format!(
            "Conjunct {}: blends and conditions this placement with their significations.",
            parts.join(", ")
        ));
    }
    if let (Some(lord), Some(lord_house)) = (
        input.house_lord.as_deref().filter(|s| !s.trim().is_empty()),
        input.house_lord_house.filter(|h| (1..=12).contains(h)),
    ) {
        modifiers.push(format!(
            "House lord {lord} sits in House {lord_house}: this house's matters are routed through House {lord_house} and {lord}'s condition."
        ));
    }
    if input.retrograde && !matches!(normalize_planet(&input.planet), Some("Rahu") | Some("Ketu")) {
        modifiers.push("Retrograde (Vakri): intensifies and internalizes this planet's themes; results often ripen through review or second attempts.".to_string());
    }
    if input.combust {
        modifiers.push("Combust (Asta): close to the Sun, so outward expression blends with ego/authority or works quietly behind the scenes.".to_string());
    }
    if let Some(nak) = input.nakshatra.as_deref().filter(|n| !n.trim().is_empty()) {
        let pada_str = input.pada.map(|p| format!(" (Pada {p})")).unwrap_or_default();
        modifiers.push(format!(
            "Placed in {nak}{pada_str} nakshatra, coloring the psychological tone."
        ));
    }
    if let Some(t) = &traits {
        modifiers.push(format!(
            "Classical sign traits — {}: guna {}, purushartha {}, body part {}, constitution {}.",
            t.sign, t.guna, t.purushartha, t.body_part, t.constitution
        ));
    }

    let sign_expression = match &traits {
        Some(t) if !t.positive_trait.is_empty() || !t.growth_area.is_empty() => format!(
            "in {} ({}, {}; lord: {}), it expresses {} and matures by balancing {}",
            sign_label, t.element, t.quality, t.lord, t.positive_trait, t.growth_area
        ),
        _ => sign_info
            .map(|s| {
                format!(
                    "in {} ({} • {}, lord: {}), it is {}",
                    sign_label, s.element, s.quality, s.lord, s.flavor
                )
            })
            .unwrap_or_else(|| format!("in {}", sign_label)),
    };

    let headline = format!(
        "{} in {} • House {} ({})",
        input.planet, sign_label, house, varga
    );
    let summary = if varga == "D1" {
        format!(
            "In {}, {} signifies {}. It occupies House {} ({}) and directs those themes toward {}; {}.",
            varga, input.planet, karaka, house, h_cat, h_mean, sign_expression
        )
    } else {
        let principle = varga_principle(&varga).trim_end_matches('.');
        format!(
            "In {} — {}. {} ({}) occupies House {}, which in this varga governs {}; {}.",
            varga, principle, input.planet, karaka, house, h_mean, sign_expression
        )
    };

    let classical_house_reference = if varga == "D1" {
        lookup_planet_in_house(&input.planet, house).map(str::to_string)
    } else {
        None
    };

    // Build the concise, chart-specific card consumed by UI clients.
    let ratio = input.strength_ratio.filter(|r| r.is_finite() && *r > 0.0);
    let raw_dignity = input.dignity.as_deref().unwrap_or("").trim();
    let mut summary_parts = vec![format!(
        "In {}, {} in {} (House {}) channels {} through {}.",
        varga, input.planet, sign_label, house, karaka, h_mean
    )];
    if let Some(sentence) = dignity_sentence(raw_dignity, ratio) {
        summary_parts.push(sentence);
    }
    if !input.conjunct_planets.is_empty() {
        let names: Vec<String> = input
            .conjunct_planets
            .iter()
            .take(4)
            .map(|name| {
                normalize_planet(name)
                    .unwrap_or(name.as_str())
                    .to_string()
            })
            .collect();
        let extra = if input.conjunct_planets.len() > 4 {
            format!(" (+{} more)", input.conjunct_planets.len() - 4)
        } else {
            String::new()
        };
        summary_parts.push(format!("Conjunct {}{} in this chart.", names.join(", "), extra));
    }
    if let (Some(lord), Some(lord_house)) = (
        input.house_lord.as_deref().filter(|s| !s.trim().is_empty()),
        input.house_lord_house.filter(|h| (1..=12).contains(h)),
    ) {
        summary_parts.push(format!(
            "House lord {lord} sits in House {lord_house}."
        ));
    }
    if input.retrograde && !matches!(normalize_planet(&input.planet), Some("Rahu") | Some("Ketu")) {
        summary_parts.push("Retrograde motion internalizes and intensifies its themes.".to_string());
    }
    if input.combust {
        summary_parts.push("Combustion blends its expression with solar themes.".to_string());
    }
    if let Some(sentence) = sign_traits_sentence(&traits) {
        summary_parts.push(sentence);
    }

    let mut card_themes: Vec<String> = Vec::new();
    push_theme(&mut card_themes, house_theme(house));
    if varga != "D1" {
        push_theme(&mut card_themes, format!("{varga} lens"));
    }
    if !raw_dignity.is_empty() {
        let label = display_dignity(raw_dignity);
        if !label.is_empty() {
            push_theme(&mut card_themes, label);
        }
    }
    if let Some(r) = ratio {
        push_theme(&mut card_themes, format!("{} Shadbala", strength_short_label(r)));
    }
    push_sign_themes(&mut card_themes, &traits);
    if let Some(nak) = input.nakshatra.as_deref().filter(|n| !n.trim().is_empty()) {
        let pada = input.pada.map(|p| format!(" (Pada {p})")).unwrap_or_default();
        push_theme(&mut card_themes, format!("{nak}{pada}"));
    }
    for name in input.conjunct_planets.iter().take(3) {
        let label = normalize_planet(name).unwrap_or(name.as_str());
        push_theme(&mut card_themes, format!("With {label}"));
    }
    if input.retrograde && !matches!(normalize_planet(&input.planet), Some("Rahu") | Some("Ketu")) {
        push_theme(&mut card_themes, "Retrograde");
    }
    if input.combust {
        push_theme(&mut card_themes, "Combust");
    }

    let mut card_factors: Vec<InterpretationFactor> = vec![
        InterpretationFactor::new(
            "Placement",
            format!("House {house} in {sign_label} ({varga})"),
        ),
        InterpretationFactor::new(
            "House theme",
            format!("{}: {}", house_theme(house), h_mean),
        ),
        InterpretationFactor::new("Varga lens", varga_principle(&varga).to_string()),
    ];
    if let Some(t) = &traits {
        let qualities = sign_factor_value(t);
        if !qualities.is_empty() {
            card_factors.push(InterpretationFactor::new("Sign qualities", qualities));
        }
    }
    if !raw_dignity.is_empty() {
        card_factors.push(InterpretationFactor::new("Dignity", display_dignity(raw_dignity)));
    }
    if let Some(r) = ratio {
        card_factors.push(InterpretationFactor::new(
            "Shadbala",
            format!("{r:.2}× required ({})", strength_short_label(r)),
        ));
    }
    if let Some(nak) = input.nakshatra.as_deref().filter(|n| !n.trim().is_empty()) {
        let pada = input.pada.map(|p| format!(" (Pada {p})")).unwrap_or_default();
        card_factors.push(InterpretationFactor::new(
            "Nakshatra",
            format!("{nak}{pada}"),
        ));
    }
    if !input.conjunct_planets.is_empty() {
        let names: Vec<String> = input
            .conjunct_planets
            .iter()
            .map(|name| {
                let label = normalize_planet(name).unwrap_or(name.as_str());
                let nature = if natural_benefic(label) {
                    "natural benefic"
                } else {
                    "natural malefic"
                };
                format!("{label} ({nature})")
            })
            .collect();
        card_factors.push(InterpretationFactor::new("Conjunct planets", names.join(", ")));
    }
    if let (Some(lord), Some(lord_house)) = (
        input.house_lord.as_deref().filter(|s| !s.trim().is_empty()),
        input.house_lord_house.filter(|h| (1..=12).contains(h)),
    ) {
        card_factors.push(InterpretationFactor::new(
            "House lord",
            format!("{lord} placed in House {lord_house}"),
        ));
    }
    let mut motion: Vec<&str> = Vec::new();
    if input.retrograde
        && !matches!(normalize_planet(&input.planet), Some("Rahu") | Some("Ketu"))
    {
        motion.push("Retrograde");
    }
    if input.combust {
        motion.push("Combust");
    }
    if !motion.is_empty() {
        card_factors.push(InterpretationFactor::new("Motion", motion.join(", ")));
    }

    let mut status_label = dignity_card_status(input.dignity.as_deref(), ratio);
    if status_label == "Chart placement" && varga != "D1" {
        status_label = format!("{varga} placement");
    }
    let card = InterpretationCard {
        summary_short: summary_parts.join(" "),
        themes: card_themes,
        factors: card_factors,
        status_label,
        classical_reference: classical_house_reference.clone(),
        caution: card_caution(),
    };

    PlanetInterpretation {
        planet: input.planet.clone(),
        varga,
        sign: sign_label.to_string(),
        house,
        house_category: h_cat,
        headline,
        summary,
        modifiers,
        card,
        classical_house_reference,
        sign_traits: traits,
    }
}

/// Input for explaining the lord of a house and its D1 placement.
#[derive(Debug, Clone, Deserialize, Default)]
pub struct HouseLordInput {
    pub house: u8,
    pub sign: String,
    pub lord: String,
    #[serde(default)]
    pub lord_house: Option<u8>,
    #[serde(default)]
    pub lord_sign: Option<String>,
    #[serde(default)]
    pub dignity: Option<String>,
    #[serde(default)]
    pub retrograde: bool,
    #[serde(default)]
    pub combust: bool,
    #[serde(default)]
    pub strength_ratio: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HouseLordInterpretation {
    pub house: u8,
    pub sign: String,
    pub lord: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lord_house: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lord_sign: Option<String>,
    pub headline: String,
    pub summary: String,
    pub modifiers: Vec<String>,
    pub card: InterpretationCard,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub classical_reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sign_traits: Option<SignTraits>,
}

/// Compose a chart-specific explanation for the lord of a house.
pub fn interpret_house_lord(input: &HouseLordInput) -> HouseLordInterpretation {
    let house = input.house.clamp(1, 12);
    let sign_label = find_sign(&input.sign)
        .map(|s| s.full)
        .unwrap_or(input.sign.as_str());
    let lord = normalize_planet(&input.lord)
        .map(str::to_string)
        .unwrap_or_else(|| input.lord.clone());
    let lord_house = input.lord_house.filter(|h| (1..=12).contains(h));
    let lord_sign_label = input
        .lord_sign
        .as_deref()
        .and_then(|s| find_sign(s).map(|x| x.full.to_string()))
        .or_else(|| input.lord_sign.clone());
    let h_mean = house_meaning_for_varga("D1", house);
    let h_cat = house_category(house);
    let traits = sign_traits(&input.sign);

    let headline = match (lord_house, lord_sign_label.as_deref()) {
        (Some(lh), Some(ls)) => {
            format!("Lord of House {house} ({sign_label}) — {lord} in {ls} (House {lh})")
        }
        (Some(lh), None) => format!("Lord of House {house} ({sign_label}) — {lord} in House {lh}"),
        _ => format!("Lord of House {house} ({sign_label}) — {lord}"),
    };

    let lord_karaka = planet_karakatva(&lord);
    let destination = match (lord_house, lord_sign_label.as_deref()) {
        (Some(lh), Some(ls)) => format!(
            "It is placed in House {lh} ({}) in {ls}, channelling House {house} matters through that house (which governs {}) and {lord}'s significations of {lord_karaka}.",
            house_category(lh),
            house_meaning_for_varga("D1", lh)
        ),
        (Some(lh), None) => format!(
            "It is placed in House {lh}, channelling House {house} matters through that house and {lord_karaka}."
        ),
        _ => format!("Evaluate {lord}'s placement and dignity to see how it delivers {lord_karaka}."),
    };
    let sign_note = traits
        .as_ref()
        .map(|t| {
            format!(
                " The house sign {sign_label} ({}, {}) expresses {} and matures by balancing {}.",
                t.element, t.quality, t.positive_trait, t.growth_area
            )
        })
        .unwrap_or_default();
    let summary = format!(
        "{lord} rules House {house} ({h_cat}: {h_mean}). {destination}{sign_note}"
    );

    let mut modifiers = Vec::new();
    if let Some(d) = input.dignity.as_deref() {
        if let Some(note) = dignity_note(d, lord_sign_label.as_deref().unwrap_or(&lord), lord_karaka) {
            modifiers.push(note);
        }
    }
    if let Some(ratio) = input.strength_ratio.filter(|r| r.is_finite() && *r > 0.0) {
        modifiers.push(strength_note(ratio));
    }
    if input.retrograde && !matches!(lord.as_str(), "Rahu" | "Ketu") {
        modifiers.push(
            "Retrograde (Vakri): internalizes and intensifies the lord's delivery; outcomes often revisit or mature after review."
                .to_string(),
        );
    }
    if input.combust {
        modifiers.push(
            "Combust (Asta): the lord's external expression blends with solar/authority themes or works quietly behind the scenes."
                .to_string(),
        );
    }

    let classical_reference = lord_house
        .and_then(|lh| lookup_house_lord(house, lh))
        .map(str::to_string);

    let ratio = input.strength_ratio.filter(|r| r.is_finite() && *r > 0.0);
    let raw_dignity = input.dignity.as_deref().unwrap_or("").trim();
    let mut card_summary_parts = vec![match (lord_house, lord_sign_label.as_deref()) {
        (Some(lh), Some(ls)) => format!(
            "{lord} rules House {house} ({}) and sits in House {lh} in {ls}, routing these matters through {} and {lord_karaka}.",
            house_theme(house),
            house_meaning_for_varga("D1", lh)
        ),
        (Some(lh), None) => format!(
            "{lord} rules House {house} ({}) and sits in House {lh}, routing these matters through that house.",
            house_theme(house)
        ),
        _ => format!(
            "{lord} rules House {house} ({}); its placement and dignity decide how these matters are delivered.",
            house_theme(house)
        ),
    }];
    if let Some(sentence) = dignity_sentence(raw_dignity, ratio) {
        card_summary_parts.push(sentence);
    }
    if input.retrograde && !matches!(lord.as_str(), "Rahu" | "Ketu") {
        card_summary_parts.push("Retrograde motion internalizes the lord's delivery.".to_string());
    }
    if input.combust {
        card_summary_parts.push("Combustion blends the lord's expression with solar themes.".to_string());
    }
    if let Some(sentence) = sign_traits_sentence(&traits) {
        card_summary_parts.push(sentence);
    }

    let mut card_themes: Vec<String> = vec![format!("House {house}: {}", house_theme(house))];
    push_sign_themes(&mut card_themes, &traits);
    push_theme(&mut card_themes, format!("Lord: {lord}"));
    if let Some(lh) = lord_house {
        push_theme(&mut card_themes, format!("Lord in House {lh}"));
    }
    if !raw_dignity.is_empty() {
        push_theme(&mut card_themes, display_dignity(raw_dignity));
    }
    if let Some(r) = ratio {
        push_theme(&mut card_themes, format!("{} Shadbala", strength_short_label(r)));
    }
    if input.retrograde && !matches!(lord.as_str(), "Rahu" | "Ketu") {
        push_theme(&mut card_themes, "Retrograde");
    }
    if input.combust {
        push_theme(&mut card_themes, "Combust");
    }

    let mut card_factors: Vec<InterpretationFactor> = vec![
        InterpretationFactor::new(
            "House",
            format!("House {house} in {sign_label}"),
        ),
        InterpretationFactor::new(
            "House theme",
            format!("{}: {}", house_theme(house), h_mean),
        ),
        InterpretationFactor::new("Ruling lord", lord.clone()),
    ];
    if let Some(lh) = lord_house {
        let placement = match lord_sign_label.as_deref() {
            Some(ls) => format!("House {lh} in {ls}"),
            None => format!("House {lh}"),
        };
        card_factors.push(InterpretationFactor::new("Lord placement", placement));
    }
    if !raw_dignity.is_empty() {
        card_factors.push(InterpretationFactor::new("Lord dignity", display_dignity(raw_dignity)));
    }
    if let Some(r) = ratio {
        card_factors.push(InterpretationFactor::new(
            "Lord Shadbala",
            format!("{r:.2}× required ({})", strength_short_label(r)),
        ));
    }
    if let Some(t) = &traits {
        let qualities = sign_factor_value(t);
        if !qualities.is_empty() {
            card_factors.push(InterpretationFactor::new("Sign qualities", qualities));
        }
    }
    let mut motion: Vec<&str> = Vec::new();
    if input.retrograde && !matches!(lord.as_str(), "Rahu" | "Ketu") {
        motion.push("Retrograde");
    }
    if input.combust {
        motion.push("Combust");
    }
    if !motion.is_empty() {
        card_factors.push(InterpretationFactor::new("Motion", motion.join(", ")));
    }

    let card = InterpretationCard {
        summary_short: card_summary_parts.join(" "),
        themes: card_themes,
        factors: card_factors,
        status_label: dignity_card_status(input.dignity.as_deref(), ratio),
        classical_reference: classical_reference.clone(),
        caution: card_caution(),
    };

    HouseLordInterpretation {
        house,
        sign: sign_label.to_string(),
        lord,
        lord_house,
        lord_sign: lord_sign_label,
        headline,
        summary,
        modifiers,
        card,
        classical_reference,
        sign_traits: traits,
    }
}

/// Structured input for a chart-specific house card.
#[derive(Debug, Clone, Deserialize)]
pub struct HouseCardInput {
    pub house: u8,
    pub sign: String,
    #[serde(default)]
    pub varga: Option<String>,
    #[serde(default)]
    pub lord: String,
    #[serde(default)]
    pub lord_house: Option<u8>,
    #[serde(default)]
    pub lord_sign: Option<String>,
    #[serde(default)]
    pub lord_dignity: Option<String>,
    #[serde(default)]
    pub lord_retrograde: bool,
    #[serde(default)]
    pub lord_combust: bool,
    #[serde(default)]
    pub lord_strength_ratio: Option<f64>,
    #[serde(default)]
    pub occupants: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HouseCard {
    pub house: u8,
    pub sign: String,
    pub varga: String,
    pub category: &'static str,
    pub meaning: String,
    pub headline: String,
    pub occupants: Vec<String>,
    pub card: InterpretationCard,
}

/// Compose a chart-specific house card including its ruling lord and occupants.
pub fn interpret_house_card(input: &HouseCardInput) -> HouseCard {
    let varga = input.varga.as_deref().unwrap_or("D1").to_ascii_uppercase();
    let house = input.house.clamp(1, 12);
    let sign_label = find_sign(&input.sign)
        .map(|s| s.full)
        .unwrap_or(input.sign.as_str());
    let h_mean = house_meaning_for_varga(&varga, house);
    let h_cat = house_category(house);
    let traits = sign_traits(&input.sign);
    let lord = normalize_planet(&input.lord)
        .map(str::to_string)
        .unwrap_or_else(|| input.lord.trim().to_string());
    let lord_house = input.lord_house.filter(|h| (1..=12).contains(h));
    let lord_sign_label = input
        .lord_sign
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(|s| {
            find_sign(s)
                .map(|x| x.full.to_string())
                .unwrap_or_else(|| s.to_string())
        });
    let ratio = input
        .lord_strength_ratio
        .filter(|r| r.is_finite() && *r > 0.0);
    let raw_dignity = input.lord_dignity.as_deref().unwrap_or("").trim();

    let headline = format!("House {house} in {sign_label} ({varga})");
    let mut summary_parts = vec![format!(
        "House {house} ({}) in {sign_label} governs {h_mean}.",
        house_theme(house)
    )];
    if !lord.is_empty() {
        let lord_text = match (lord_house, lord_sign_label.as_deref()) {
            (Some(lh), Some(ls)) => format!(
                "{lord} rules this house and sits in House {lh} in {ls}, linking these matters to {} and {}.",
                house_meaning_for_varga("D1", lh),
                planet_karakatva(&lord)
            ),
            (Some(lh), None) => format!(
                "{lord} rules this house and sits in House {lh}, linking these matters to that house and {}.",
                planet_karakatva(&lord)
            ),
            _ => format!(
                "{lord} rules this house; its placement and dignity decide how these matters are delivered."
            ),
        };
        summary_parts.push(lord_text);
        if let Some(sentence) = dignity_sentence(raw_dignity, ratio) {
            summary_parts.push(sentence);
        }
        if input.lord_retrograde && !matches!(lord.as_str(), "Rahu" | "Ketu") {
            summary_parts.push("Its lord is retrograde, internalizing delivery.".to_string());
        }
        if input.lord_combust {
            summary_parts.push("Its lord is combust, blending delivery with solar themes.".to_string());
        }
    }
    if !input.occupants.is_empty() {
        summary_parts.push(format!(
            "Occupying planets: {}.",
            input.occupants.join(", ")
        ));
    } else {
        summary_parts
            .push("No planets occupy this house; its themes operate mainly through the sign lord.".to_string());
    }
    if let Some(sentence) = sign_traits_sentence(&traits) {
        summary_parts.push(sentence);
    }

    let classical_reference = if varga == "D1" {
        lord_house
            .and_then(|lh| lookup_house_lord(house, lh))
            .map(str::to_string)
    } else {
        None
    };

    let mut themes: Vec<String> = Vec::new();
    push_theme(&mut themes, house_theme(house));
    if varga != "D1" {
        push_theme(&mut themes, format!("{varga} lens"));
    }
    push_sign_themes(&mut themes, &traits);
    if !lord.is_empty() {
        push_theme(&mut themes, format!("Lord: {lord}"));
    }
    if let Some(lh) = lord_house {
        push_theme(&mut themes, format!("Lord in House {lh}"));
    }
    if !raw_dignity.is_empty() {
        push_theme(&mut themes, display_dignity(raw_dignity));
    }
    if let Some(r) = ratio {
        push_theme(&mut themes, format!("{} Shadbala", strength_short_label(r)));
    }
    if input.occupants.is_empty() {
        push_theme(&mut themes, "Vacant house");
    } else {
        push_theme(
            &mut themes,
            format!(
                "{} planet{} here",
                input.occupants.len(),
                if input.occupants.len() == 1 { "" } else { "s" }
            ),
        );
    }

    let mut factors: Vec<InterpretationFactor> = vec![
        InterpretationFactor::new("House", format!("House {house} in {sign_label}")),
        InterpretationFactor::new(
            "House theme",
            format!("{}: {}", house_theme(house), h_mean),
        ),
    ];
    if !lord.is_empty() {
        factors.push(InterpretationFactor::new(
            "Ruling lord",
            lord.clone(),
        ));
    }
    if let Some(lh) = lord_house {
        let placement = match lord_sign_label.as_deref() {
            Some(ls) => format!("House {lh} in {ls}"),
            None => format!("House {lh}"),
        };
        factors.push(InterpretationFactor::new("Lord placement", placement));
    }
    if !raw_dignity.is_empty() {
        factors.push(InterpretationFactor::new(
            "Lord dignity",
            display_dignity(raw_dignity),
        ));
    }
    if let Some(r) = ratio {
        factors.push(InterpretationFactor::new(
            "Lord Shadbala",
            format!("{r:.2}× required ({})", strength_short_label(r)),
        ));
    }
    if let Some(t) = &traits {
        let qualities = sign_factor_value(t);
        if !qualities.is_empty() {
            factors.push(InterpretationFactor::new("Sign qualities", qualities));
        }
    }
    factors.push(InterpretationFactor::new(
        "Occupants",
        if input.occupants.is_empty() {
            "None".to_string()
        } else {
            input.occupants.join(", ")
        },
    ));
    let mut motion: Vec<&str> = Vec::new();
    if input.lord_retrograde && !matches!(lord.as_str(), "Rahu" | "Ketu") {
        motion.push("Retrograde");
    }
    if input.lord_combust {
        motion.push("Combust");
    }
    if !motion.is_empty() {
        factors.push(InterpretationFactor::new("Lord motion", motion.join(", ")));
    }
    if varga != "D1" {
        factors.push(InterpretationFactor::new(
            "Varga lens",
            varga_principle(&varga).to_string(),
        ));
    }

    let status_label = if lord.is_empty() {
        "House focus".into()
    } else {
        format!(
            "Lord: {}",
            dignity_card_status(input.lord_dignity.as_deref(), ratio)
        )
    };
    let card = InterpretationCard {
        summary_short: summary_parts.join(" "),
        themes,
        factors,
        status_label,
        classical_reference: classical_reference.clone(),
        caution: card_caution(),
    };

    HouseCard {
        house,
        sign: sign_label.to_string(),
        varga,
        category: h_cat,
        meaning: h_mean.to_string(),
        headline,
        occupants: input.occupants.clone(),
        card,
    }
}

/// Structured classical yoga interpretation.
#[derive(Debug, Clone, Serialize)]
pub struct YogaInterpretation {
    pub key: String,
    pub title: String,
    pub rule: String,
    pub result: String,
    pub explanation: String,
    pub planets: Vec<String>,
    pub matched_classical_reference: bool,
    /// Broad presentation category (e.g. Raja Yoga, Pancha Mahapurusha,
    /// Nabhasa / Pattern, Arishta / Affliction).
    pub category: String,
    /// UI priority tier: raja | major | notable | pattern | minor | variant | affliction.
    pub tier: String,
    /// Base key shared by numbered/variation entries so near-duplicates can be grouped.
    pub group_key: String,
    pub group_title: String,
    pub is_variant: bool,
    /// Chart-specific strength observation from actual participant placements
    /// (our analysis extension; empty when no placement context was supplied).
    pub strength_note: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cancellation_note: Option<String>,
    pub card: InterpretationCard,
}

fn yoga_group_key(key: &str) -> String {
    let trimmed = key.trim().trim_end_matches(|c: char| c.is_ascii_digit());
    let trimmed = trimmed.trim_end_matches('_');
    trimmed
        .strip_suffix("_variation")
        .unwrap_or(trimmed)
        .to_string()
}

fn yoga_is_variant_key(key: &str) -> bool {
    yoga_group_key(key) != key.trim()
}

fn is_nabhasa_base(base: &str) -> bool {
    matches!(
        base,
        "rajju_yoga"
            | "musala_yoga"
            | "nala_yoga"
            | "maalaa_yoga"
            | "sarpa_yoga"
            | "gadaa_yoga"
            | "sakata_yoga"
            | "vihanga_yoga"
            | "sringaataka_yoga"
            | "hala_yoga"
            | "vajra_yoga"
            | "yava_yoga"
            | "kamala_yoga"
            | "vaapi_yoga"
            | "yoopa_yoga"
            | "sara_yoga"
            | "ishu_yoga"
            | "sakti_yoga"
            | "danda_yoga"
            | "nav_yoga"
            | "naukaa_yoga"
            | "koota_yoga"
            | "chatra_yoga"
            | "chaapa_yoga"
            | "ardha_chandra_yoga"
            | "chakra_yoga"
            | "samudra_yoga"
            | "veenaa_yoga"
            | "daama_yoga"
            | "paasa_yoga"
            | "kedaara_yoga"
            | "soola_yoga"
            | "gola_yoga"
            | "yuga_yoga"
            | "dhur_yoga"
    )
}

fn is_affliction_yoga(key: &str) -> bool {
    let base = yoga_group_key(key);
    let direct = matches!(
        base.as_str(),
        "asubha_yoga"
            | "kemadruma_yoga"
            | "dharidhra_yoga"
            | "krisanga_yoga"
            | "rogagrastha_yoga"
            | "dehasthoulya_yoga"
            | "mathibhramana_yoga"
            | "anapathya_yoga"
            | "aputhra_yoga"
            | "rajabhrashta_yoga"
            | "raja_bhanga_yoga"
            | "galakarna_yoga"
            | "karascheda_yoga"
            | "sirachcheda_yoga"
            | "dhurmarana_yoga"
            | "yuddha_marana_yoga"
            | "jayavirodha_yoga"
    );
    if direct {
        return true;
    }
    // `amaranantha_dhana_yoga` ("wealth until death") contains the
    // letters "marana" inside "amaranantha"; it is a Dhana/wealth yoga,
    // not an affliction. Exclude that stem before substring matching.
    if base.starts_with("amaranantha") {
        return false;
    }
    [
        "saapa",
        "sapa",
        "nasa",
        "roga",
        "marana",
        "cheda",
        "heena",
        "hina",
        "bhanga",
        "bhandhana",
        "apakeerthi",
        "khalwata",
        "nishturabhashi",
        "vishaprayoga",
        "sarpaganda",
        "vakchalana",
        "asatyavadi",
        "parihasaka",
        "netranasa",
        "andha_yoga",
        "mooka_yoga",
        "jada_yoga",
        "vrana_yoga",
        "kushtaroga",
        "kshayaroga",
        "vaatharoga",
        "swetakushta",
        "guhyaroga",
        "angaheena",
        "pisacha_grastha",
        "putrakalatraheena",
        "bharyasahavyabhichara",
        "vamsacheda",
    ]
    .iter()
    .any(|needle| base.contains(needle))
}

fn yoga_classification(key: &str) -> (String, &'static str, String, String, bool) {
    let k = key.trim().to_ascii_lowercase();
    let group_key = yoga_group_key(&k);
    let is_variant = yoga_is_variant_key(&k);
    let group_title = prettify_key(&group_key);
    let (category, base_tier): (&str, &str) = if matches!(
        k.as_str(),
        "dharma_karmadhipati_raja_yoga" | "vipareetha_raja_yoga" | "neecha_bhanga_raja_yoga"
    ) {
        ("Raja Yoga", "raja")
    } else if matches!(
        group_key.as_str(),
        "ruchaka_yoga" | "bhadra_yoga" | "sasa_yoga" | "maalavya_yoga" | "hamsa_yoga"
    ) {
        ("Pancha Mahapurusha", "major")
    } else if matches!(
        group_key.as_str(),
        "gaja_kesari_yoga"
            | "chandra_mangala_yoga"
            | "amala_yoga"
            | "srik_yoga"
            | "lakshmi_yoga"
            | "mahabhagya_yoga"
            | "vasumathi_yoga"
            | "kalpadruma_yoga"
            | "brahma_yoga"
            | "vishnu_yoga"
            | "siva_yoga"
            | "hari_yoga"
            | "hara_yoga"
    ) {
        ("Notable Classical Yoga", "major")
    } else if matches!(
        group_key.as_str(),
        "harsha_yoga" | "sarala_yoga" | "vimala_yoga"
    ) {
        ("Vipareeta / Raja-like", "notable")
    } else if is_affliction_yoga(&k) {
        ("Arishta / Affliction", "affliction")
    } else if is_nabhasa_base(&group_key) {
        ("Nabhasa / Pattern", "pattern")
    } else if k.contains("chandra")
        || matches!(
            group_key.as_str(),
            "vesi_yoga"
                | "vosi_yoga"
                | "ubhayachara_yoga"
                | "sunaphaa_yoga"
                | "anaphaa_yoga"
                | "duradhara_yoga"
                | "adhi_yoga"
        )
    {
        ("Chandra / Moon Yoga", "minor")
    } else if group_key.contains("dhana") {
        ("Dhana / Wealth Yoga", "minor")
    } else {
        ("Classical Yoga", "minor")
    };
    let tier = if is_variant { "variant" } else { base_tier };
    (category.to_string(), tier, group_key, group_title, is_variant)
}

fn yoga_strength_notes(
    planets: &[String],
    briefs: &[(String, PlanetBrief)],
) -> (String, Option<String>) {
    if briefs.is_empty() {
        return (String::new(), None);
    }
    let mut strong: Vec<String> = Vec::new();
    let mut weak: Vec<String> = Vec::new();
    let mut combust: Vec<String> = Vec::new();
    let mut retro: Vec<String> = Vec::new();
    for raw in planets {
        let Some(label) = normalize_planet(raw) else {
            continue;
        };
        let Some((_, brief)) = briefs
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(label))
        else {
            continue;
        };
        let mut is_strong = false;
        let mut is_weak = false;
        if let Some(d) = brief.dignity.as_deref() {
            let dl = d.to_ascii_lowercase();
            if dl.contains("exalt") || dl.contains("own") || dl.contains("mool") || dl.contains("swa") {
                is_strong = true;
            }
            if dl.contains("debilit") {
                is_weak = true;
            }
        }
        if let Some(r) = brief.strength_ratio.filter(|r| r.is_finite() && *r > 0.0) {
            if r >= 1.25 {
                is_strong = true;
            }
            if r < 0.95 {
                is_weak = true;
            }
        }
        if is_strong && !strong.iter().any(|x| x == label) {
            strong.push(label.to_string());
        }
        if is_weak && !weak.iter().any(|x| x == label) {
            weak.push(label.to_string());
        }
        if brief.combust && !combust.iter().any(|x| x == label) {
            combust.push(label.to_string());
        }
        if brief.retrograde
            && !matches!(label, "Rahu" | "Ketu")
            && !retro.iter().any(|x| x == label)
        {
            retro.push(label.to_string());
        }
    }
    let mut clauses: Vec<String> = Vec::new();
    if !strong.is_empty() {
        clauses.push(format!("strong dignity/Shadbala: {}", strong.join(", ")));
    }
    if !weak.is_empty() {
        clauses.push(format!(
            "weak or debilitated: {}",
            weak.join(", ")
        ));
    }
    if !combust.is_empty() {
        clauses.push(format!("combust: {}", combust.join(", ")));
    }
    if !retro.is_empty() {
        clauses.push(format!("retrograde: {}", retro.join(", ")));
    }
    if clauses.is_empty() {
        return (String::new(), None);
    }
    let note = format!("Chart strength check (our analysis): {}.", clauses.join("; "));
    let caution = if !weak.is_empty() || !combust.is_empty() {
        Some(
            "Chart-strength caution (our analysis, not a full classical cancellation ruling): weak, debilitated or combust participant(s) may mute or delay results; check aspects and dasha timing."
                .to_string(),
        )
    } else {
        None
    };
    (note, caution)
}

fn build_yoga_card(
    rule: &str,
    result: &str,
    explanation: &str,
    planets: &[String],
    matched: bool,
) -> InterpretationCard {
    let source_text = if !result.trim().is_empty() {
        result
    } else if !rule.trim().is_empty() {
        rule
    } else {
        explanation
    };
    let core = first_sentence(source_text, 230);
    let formed = if planets.is_empty() {
        String::new()
    } else {
        format!(" Formed in this chart by {}.", planets.join(", "))
    };
    let summary_short = if core.is_empty() {
        format!("Detected yoga combination.{formed}")
    } else {
        format!("{core}{formed}")
    };

    let mut themes: Vec<String> = Vec::new();
    for planet in planets.iter().take(4) {
        let label = normalize_planet(planet).unwrap_or(planet.as_str());
        push_theme(&mut themes, label);
    }
    push_theme(
        &mut themes,
        if matched {
            "Classical rule matched"
        } else {
            "Detected combination"
        },
    );

    let mut factors = vec![InterpretationFactor::new(
        "Participating planets",
        if planets.is_empty() {
            "Not specified".to_string()
        } else {
            planets.join(", ")
        },
    )];
    if !rule.trim().is_empty() {
        factors.push(InterpretationFactor::new("Formation rule", rule.trim()));
    }
    if !result.trim().is_empty() {
        factors.push(InterpretationFactor::new(
            "Classical result",
            clip_card_text(result, 260),
        ));
    }
    factors.push(InterpretationFactor::new(
        "Reference status",
        if matched {
            "Matched classical yoga reference"
        } else {
            "Engine yoga rule / general result"
        },
    ));

    InterpretationCard {
        summary_short,
        themes,
        factors,
        status_label: if matched {
            "Classical rule matched".into()
        } else {
            "Detected yoga".into()
        },
        classical_reference: if rule.trim().is_empty() {
            None
        } else {
            Some(format!("Formation: {}\nResult: {}", rule.trim(), result.trim()))
        },
        caution: card_caution(),
    }
}

fn prettify_key(key: &str) -> String {
    key.split('_')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let mut chars = p.chars();
            match chars.next() {
                Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn lookup_yoga_entry(name: &str) -> Option<&'static Value> {
    let data = classical_data();
    let map = data.raw.get("yogas")?.as_object()?;
    if let Some(v) = map.get(name) {
        return Some(v);
    }
    let canon = canonical_key(name);
    if let Some(v) = map.get(&canon) {
        return Some(v);
    }
    let mapped = data.yoga_keys.get(&canon)?;
    map.get(mapped)
}

fn legacy_yoga_result(name: &str) -> Option<&'static str> {
    let n = name.to_ascii_lowercase();
    if (n.contains("budha") && n.contains("aditya")) || n.contains("budhaditya") || n.contains("nipuna") {
        Some("Sun and Mercury together sharpen intellect, analysis, writing, and practical judgment (strongest when Mercury is not tightly combust).")
    } else if n.contains("gaja") && n.contains("kesari") {
        Some("Jupiter in a kendra from the Moon: classical indicator of wisdom, respected standing, and steady recovery from setbacks.")
    } else if n.contains("hamsa") {
        Some("Pancha Mahapurusha Yoga (Jupiter in own/exalted sign in a kendra): favors integrity, teaching, wisdom, and honorable reputation.")
    } else if n.contains("malavya") {
        Some("Pancha Mahapurusha Yoga (Venus in own/exalted sign in a kendra): favors artistic taste, comfort, diplomacy, and harmonious partnerships.")
    } else if n.contains("ruchaka") {
        Some("Pancha Mahapurusha Yoga (Mars in own/exalted sign in a kendra): gives courage, decisive leadership, stamina, and protective drive.")
    } else if n.contains("bhadra") {
        Some("Pancha Mahapurusha Yoga (Mercury in own/exalted sign in a kendra): enhances scholarship, eloquence, strategy, and commercial acumen.")
    } else if n.contains("sasa") || n.contains("shasha") {
        Some("Pancha Mahapurusha Yoga (Saturn in own/exalted sign in a kendra): builds enduring authority, discipline, patience, and large-scale responsibility.")
    } else if n.contains("neecha") && n.contains("bhanga") {
        Some("Cancellation of planetary debilitation: early friction converts into standout capability and late-blooming mastery.")
    } else if n.contains("viparita") || n.contains("vipreet") {
        Some("Dusthana lord placed in another dusthana (6/8/12): classical reversal pattern where adversity creates unexpected strength.")
    } else if n.contains("kala") && n.contains("sarpa") {
        Some("All seven classical planets placed on one side of the Rahu–Ketu axis: concentrates focus into strong ambition and decisive turns.")
    } else if n.contains("guru") && n.contains("chandala") {
        Some("Jupiter conjunct Rahu: blends idealism with unconventional questioning; thrives with grounded ethics and discernment.")
    } else if n.contains("shrapit") {
        Some("Saturn and Rahu conjoined: emphasizes patience, integrity, and steady effort before durable rewards mature.")
    } else {
        None
    }
}

/// Structured classical interpretation for a detected yoga.
pub fn interpret_yoga_detailed(
    name: &str,
    planets: &[String],
    raw_description: Option<&str>,
) -> YogaInterpretation {
    let formed = if planets.is_empty() {
        String::new()
    } else {
        format!(" Formed by: {}.", planets.join(", "))
    };
    if let Some(entry) = lookup_yoga_entry(name) {
        let title = entry
            .get("title")
            .and_then(Value::as_str)
            .filter(|s| !s.trim().is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| prettify_key(name));
        let rule = entry
            .get("rule")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let result = entry
            .get("result")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let explanation = if !rule.is_empty() && !result.is_empty() {
            format!("{result}{formed} Classical rule: {rule}")
        } else if !result.is_empty() {
            format!("{result}{formed}")
        } else if !rule.is_empty() {
            format!("{rule}{formed}")
        } else {
            format!("Classical yoga ({name}).{formed}")
        };
        let card = build_yoga_card(&rule, &result, &explanation, planets, true);
        let (category, tier, group_key, group_title, is_variant) = yoga_classification(name);
        return YogaInterpretation {
            key: name.to_string(),
            title,
            rule,
            result,
            explanation,
            planets: planets.to_vec(),
            matched_classical_reference: true,
            category,
            tier: tier.to_string(),
            group_key,
            group_title,
            is_variant,
            strength_note: String::new(),
            cancellation_note: None,
            card,
        };
    }

    let raw = raw_description
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let result = legacy_yoga_result(name)
        .map(str::to_string)
        .or_else(|| raw.clone())
        .unwrap_or_else(|| {
            format!(
                "Classical yoga ({name}) linking specific houses and lords; results mature during the Dasha/Antardasha of the participating planets."
            )
        });
    let rule = raw.unwrap_or_else(|| {
        "Formed by the detected planetary/house relationship; judge strength by dignity, aspects and dasha.".to_string()
    });
    let explanation = format!("{result}{formed} Classical rule: {rule}");
    let card = build_yoga_card(&rule, &result, &explanation, planets, false);
    let (category, tier, group_key, group_title, is_variant) = yoga_classification(name);
    YogaInterpretation {
        key: name.to_string(),
        title: prettify_key(name),
        rule,
        result,
        explanation,
        planets: planets.to_vec(),
        matched_classical_reference: false,
        category,
        tier: tier.to_string(),
        group_key,
        group_title,
        is_variant,
        strength_note: String::new(),
        cancellation_note: None,
        card,
    }
}

/// Yoga interpretation enriched with actual chart placement briefs for
/// participating planets. The strength/caution notes are our deterministic
/// chart-strength extension (clearly labelled in the text), not a claim of
/// full classical cancellation analysis.
pub fn interpret_yoga_with_briefs(
    name: &str,
    planets: &[String],
    raw_description: Option<&str>,
    briefs: &[(String, PlanetBrief)],
) -> YogaInterpretation {
    let mut out = interpret_yoga_detailed(name, planets, raw_description);
    let (strength_note, cancellation_note) = yoga_strength_notes(planets, briefs);
    if !strength_note.is_empty() {
        out.card.factors.push(InterpretationFactor::new(
            "Chart strength (our analysis)",
            strength_note.clone(),
        ));
    }
    if let Some(note) = &cancellation_note {
        out.card.factors.push(InterpretationFactor::new(
            "Chart-strength caution (our analysis)",
            note.clone(),
        ));
    }
    out.strength_note = strength_note;
    out.cancellation_note = cancellation_note;
    out
}

/// Classical interpretation string for a detected yoga (compatibility API).
pub fn interpret_yoga(name: &str, planets: &[String], raw_description: Option<&str>) -> String {
    interpret_yoga_detailed(name, planets, raw_description).explanation
}

/// Optional chart-specific context for dosha explanations.
#[derive(Debug, Clone, Default)]
pub struct DoshaContext {
    /// Relevant house for the dosha (Rahu house for Kala Sarpa, Mars house for
    /// Manglik/Ghata, Jupiter house for Guru Chandala, Saturn house for Shrapit).
    pub house: Option<u8>,
    /// Classical exception/cancellation flag (e.g. Manglik exceptions).
    pub exceptions: bool,
    /// Moon nakshatra name (for Ganda Moola).
    pub moon_nakshatra: Option<String>,
    /// Classical condition indices triggered in this chart (e.g. Pitru dosha
    /// indicators from the engine's dosha condition list).
    pub conditions: Vec<u8>,
}

fn dosha_dataset_key(key: &str) -> Option<&'static str> {
    let k = key.to_ascii_lowercase().replace(' ', "_");
    if k.contains("kala") && k.contains("sarpa") {
        Some("kala_sarpa")
    } else if k.contains("manglik") || k.contains("mangal") || k.contains("kuja") {
        Some("manglik")
    } else if k.contains("pitru") || k.contains("pitra") {
        Some("pitru")
    } else if k.contains("guru") && (k.contains("chandal") || k.contains("chandala")) {
        Some("guru_chandal")
    } else if k.contains("kalathra") {
        Some("kalathra")
    } else if k.contains("ganda") {
        Some("ganda_moola")
    } else if k.contains("ghata") {
        Some("ghata")
    } else if k.contains("shrapit") {
        Some("shrapit")
    } else {
        None
    }
}

fn dosha_fallback(key: &str, present: bool) -> String {
    let k = key.to_ascii_lowercase();
    let base = if k.contains("manglik") || k.contains("mangal") || k.contains("kuja") {
        "Mars occupies a kendra/dusthana (1st, 4th, 7th, 8th, or 12th; 2nd in some South Indian traditions) from Lagna, Moon or Venus. This adds drive and intensity in partnerships; classical sign/house exceptions and both partners' charts should be considered before treating it as a flaw."
    } else if k.contains("kala") && k.contains("sarpa") {
        "All seven traditional planets lie on one side of the Rahu–Ketu axis. Traditionally channelled into intense focus and strong ambition; not a verdict."
    } else if k.contains("guru") && k.contains("chandal") {
        "Jupiter conjoined Rahu or Ketu. Blends wisdom with unconventional questioning; demands clear ethics and discernment."
    } else if k.contains("pitru") || k.contains("pitra") {
        "Affliction involving the Sun/Moon/9th house or Rahu–Ketu (e.g. Sun, Moon or Rahu in the 9th, or Ketu in the 4th). Traditionally points to lineage duties and respect for elders."
    } else if k.contains("kalathra") {
        "Affliction to the 7th house/lord or Venus, highlighting the need for conscious communication and balance in partnership."
    } else if k.contains("ganda") {
        "Moon at birth in one of the six Gandamoola nakshatras — Ashwini, Ashlesha, Magha, Jyeshtha, Mula or Revati. Traditionally requires early-care support; not a verdict."
    } else if k.contains("ghata") {
        "Mars–Saturn conjunction in a house; combines initiative with discipline and can create friction that needs channelled effort."
    } else if k.contains("shrapit") {
        "Saturn conjoined Rahu; traditionally emphasizes patience, integrity and long-term karmic lessons."
    } else {
        "Traditional Vedic chart check indicating an area for conscious awareness and balance."
    };
    if present {
        format!("Present — {base}")
    } else {
        format!("Not triggered — {base}")
    }
}

fn classical_dosha_text(key: &str, present: bool, ctx: &DoshaContext) -> Option<&'static str> {
    let data_key = dosha_dataset_key(key)?;
    let data = classical_data();
    let arr = data.raw.get("doshas")?.get(data_key)?.as_array()?;
    if !present {
        let first = arr.first()?.as_str()?.trim();
        return if first.is_empty() { None } else { Some(first) };
    }
    let at = |idx: usize| -> Option<&'static str> {
        arr.get(idx)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    let house = ctx.house.filter(|h| (1..=12).contains(h));
    match data_key {
        "manglik" | "kala_sarpa" | "guru_chandal" | "ghata" | "shrapit" => {
            if let Some(h) = house {
                if let Some(msg) = at(h as usize) {
                    if !msg.to_ascii_lowercase().contains("there is no") {
                        return Some(msg);
                    }
                }
            }
            at(arr.len().saturating_sub(1)).or_else(|| at(1))
        }
        "kalathra" => at(2).or_else(|| at(arr.len().saturating_sub(1))),
        "pitru" => at(arr.len().saturating_sub(1)).or_else(|| at(1)),
        "ganda_moola" => {
            if let Some(nak) = ctx.moon_nakshatra.as_deref() {
                let target = nak.trim().to_ascii_lowercase();
                for i in 1..arr.len().saturating_sub(1) {
                    if let Some(msg) = at(i) {
                        let lower = msg.to_ascii_lowercase();
                        let matched = if matches!(target.as_str(), "mula" | "moola" | "mool") {
                            // The Mula entry starts "If Moon is in Sagittarius
                            // ... Mool Nakshatra"; do not match the summary's
                            // "Gandmool Nakshatra" text in other entries.
                            lower.contains(" mool nakshatra") || lower.contains(" mula nakshatra")
                        } else {
                            lower.contains(&target)
                                || (target == "revati" && lower.contains("rewati"))
                        };
                        if matched {
                            return Some(msg);
                        }
                    }
                }
            }
            at(arr.len().saturating_sub(1)).or_else(|| at(1))
        }
        _ => at(arr.len().saturating_sub(1)).or_else(|| at(1)),
    }
}

pub fn interpret_dosha_with_context(key: &str, present: bool, ctx: &DoshaContext) -> String {
    let k = key.to_ascii_lowercase();
    let is_pitru = k.contains("pitru") || k.contains("pitra");
    let mut text = if present && is_pitru && !ctx.conditions.is_empty() {
        let data = classical_data();
        let reasons: Vec<&str> = data
            .raw
            .get("doshas")
            .and_then(|d| d.get("pitru"))
            .and_then(Value::as_array)
            .map(|arr| {
                ctx.conditions
                    .iter()
                    .filter_map(|&idx| arr.get(idx as usize).and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        if reasons.is_empty() {
            classical_dosha_text(key, present, ctx)
                .map(str::to_string)
                .unwrap_or_else(|| dosha_fallback(key, present))
        } else {
            let joined = reasons
                .iter()
                .map(|r| r.trim().trim_end_matches('.'))
                .collect::<Vec<_>>()
                .join("; ");
            format!(
                "Pitru Dosha is a karmic debt of the ancestors in classical Jyotish. Indicators present in this chart: {}. Traditionally addressed through respect for elders, ancestral rites and charitable service; judge the 9th house, Sun and Moon condition with the full chart rather than treating it as a verdict.",
                joined
            )
        }
    } else {
        classical_dosha_text(key, present, ctx)
            .map(str::to_string)
            .unwrap_or_else(|| dosha_fallback(key, present))
    };
    if present && ctx.exceptions && k.contains("manglik") {
        text.push_str(
            " Classical cancellation/exception factors are present in this chart and can reduce the dosha's intensity; assess both partners' charts rather than treating it as a verdict.",
        );
    }
    text
}

/// Classical interpretation for a dosha check including practical balance note.
pub fn interpret_dosha(key: &str, present: bool) -> String {
    interpret_dosha_with_context(key, present, &DoshaContext::default())
}

/// Card-ready, non-fatalistic dosha result for UI display.
#[derive(Debug, Clone, Serialize)]
pub struct DoshaCard {
    pub key: String,
    pub display_name: String,
    pub status: String,
    pub status_label: String,
    pub headline: String,
    pub summary_short: String,
    pub themes: Vec<String>,
    pub factors: Vec<InterpretationFactor>,
    pub classical_reference: Option<String>,
    pub caution: String,
}

fn dosha_display_name(key: &str) -> String {
    let k = key.to_ascii_lowercase();
    if k.contains("kala") && k.contains("sarpa") {
        "Kala Sarpa".into()
    } else if k.contains("manglik") || k.contains("mangal") || k.contains("kuja") {
        "Manglik / Kuja".into()
    } else if k.contains("pitru") || k.contains("pitra") {
        "Pitru Dosha".into()
    } else if k.contains("guru") && (k.contains("chandal") || k.contains("chandala")) {
        "Guru Chandala".into()
    } else if k.contains("kalathra") {
        "Kalathra Dosha".into()
    } else if k.contains("ganda") {
        "Ganda Moola".into()
    } else if k.contains("ghata") {
        "Ghata Dosha".into()
    } else if k.contains("shrapit") {
        "Shrapit Dosha".into()
    } else {
        prettify_key(&key.replace(' ', "_"))
    }
}

fn pitru_condition_texts(ctx: &DoshaContext) -> Vec<String> {
    if ctx.conditions.is_empty() {
        return Vec::new();
    }
    let data = classical_data();
    data.raw
        .get("doshas")
        .and_then(|d| d.get("pitru"))
        .and_then(Value::as_array)
        .map(|arr| {
            ctx.conditions
                .iter()
                .filter_map(|&idx| arr.get(idx as usize).and_then(Value::as_str))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// Compose a structured dosha card from the engine's actual dosha flags/context.
pub fn interpret_dosha_card(key: &str, present: bool, ctx: &DoshaContext) -> DoshaCard {
    let k = key.to_ascii_lowercase();
    let display_name = dosha_display_name(key);
    let is_manglik = k.contains("manglik") || k.contains("mangal") || k.contains("kuja");
    let exceptions_apply = present && ctx.exceptions && is_manglik;
    let (status, status_label) = if !present {
        ("not_present", "Not formed in this chart")
    } else if exceptions_apply {
        ("present_with_exceptions", "Present — classical exceptions apply")
    } else {
        ("present", "Present in this chart")
    };
    let explanation = interpret_dosha_with_context(key, present, ctx);

    let mut themes: Vec<String> = Vec::new();
    push_theme(&mut themes, status_label);
    if is_manglik {
        push_theme(&mut themes, "Mars");
        push_theme(&mut themes, "Partnership intensity");
    } else if k.contains("kala") && k.contains("sarpa") {
        push_theme(&mut themes, "Rahu–Ketu axis");
        push_theme(&mut themes, "Concentrated focus");
    } else if k.contains("guru") && (k.contains("chandal") || k.contains("chandala")) {
        push_theme(&mut themes, "Jupiter");
        push_theme(&mut themes, "Rahu/Ketu");
        push_theme(&mut themes, "Discernment");
    } else if k.contains("pitru") || k.contains("pitra") {
        push_theme(&mut themes, "Lineage karma");
        push_theme(&mut themes, "Ancestral duties");
    } else if k.contains("ganda") {
        push_theme(&mut themes, "Moon nakshatra");
        if let Some(nak) = ctx.moon_nakshatra.as_deref().filter(|s| !s.trim().is_empty()) {
            push_theme(&mut themes, nak.trim().to_string());
        }
    } else if k.contains("kalathra") {
        push_theme(&mut themes, "7th-house partnership");
        push_theme(&mut themes, "Communication");
    } else if k.contains("ghata") {
        push_theme(&mut themes, "Mars–Saturn");
        push_theme(&mut themes, "Discipline");
    } else if k.contains("shrapit") {
        push_theme(&mut themes, "Saturn–Rahu");
        push_theme(&mut themes, "Patience");
    } else {
        push_theme(&mut themes, display_name.clone());
    }
    if let Some(h) = ctx.house.filter(|h| (1..=12).contains(h)) {
        push_theme(&mut themes, format!("House {h}: {}", house_theme(h)));
    }

    let summary_short = if !present {
        format!("{display_name} is not triggered by the engine's classical checks for this chart.")
    } else if is_manglik {
        match ctx.house.filter(|h| (1..=12).contains(h)) {
            Some(h) => format!(
                "Mars is in House {h} in this chart and the classical Manglik/Kuja check is flagged; assess the full chart and both partners rather than treating it as a verdict."
            ),
            None => "The classical Manglik/Kuja check is flagged in this chart; assess the full chart and both partners rather than treating it as a verdict.".to_string(),
        }
    } else if k.contains("kala") && k.contains("sarpa") {
        match ctx.house.filter(|h| (1..=12).contains(h)) {
            Some(h) => format!(
                "All seven traditional planets lie on one side of the Rahu–Ketu axis (Rahu in House {h} in this chart), classically read as concentrated focus rather than a verdict."
            ),
            None => "All seven traditional planets lie on one side of the Rahu–Ketu axis, classically read as concentrated focus rather than a verdict.".to_string(),
        }
    } else if k.contains("guru") && (k.contains("chandal") || k.contains("chandala")) {
        match ctx.house.filter(|h| (1..=12).contains(h)) {
            Some(h) => format!(
                "Jupiter shares a house/sign with Rahu or Ketu in House {h} in this chart; this blends wisdom with unconventional questioning and asks for clear ethics and discernment."
            ),
            None => "Jupiter shares a house/sign with Rahu or Ketu in this chart; this blends wisdom with unconventional questioning and asks for clear ethics and discernment.".to_string(),
        }
    } else if k.contains("pitru") || k.contains("pitra") {
        let reasons = pitru_condition_texts(ctx);
        if reasons.is_empty() {
            clip_card_text(&explanation, 240)
        } else {
            let joined = reasons
                .iter()
                .map(|r| r.trim().trim_end_matches('.'))
                .collect::<Vec<_>>()
                .join("; ");
            format!("Classical Pitru indicators present in this chart: {joined}.")
        }
    } else if k.contains("ganda") {
        match ctx
            .moon_nakshatra
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            Some(nak) => format!(
                "Moon is in {} in this chart, one of the six Gandamoola nakshatras; classical tradition emphasizes early-life support and care, not a verdict.",
                nak.trim()
            ),
            None => clip_card_text(&explanation, 240),
        }
    } else if k.contains("kalathra") {
        "The engine's Kalathra/7th-house checks flag partnership themes in this chart; conscious communication and comparing both charts matter more than a label.".to_string()
    } else if k.contains("ghata") {
        match ctx.house.filter(|h| (1..=12).contains(h)) {
            Some(h) => format!(
                "Mars and Saturn share a house/sign in House {h} in this chart; drive and discipline combine and need constructive channelling."
            ),
            None => "Mars and Saturn share a house/sign in this chart; drive and discipline combine and need constructive channelling.".to_string(),
        }
    } else if k.contains("shrapit") {
        match ctx.house.filter(|h| (1..=12).contains(h)) {
            Some(h) => format!(
                "Saturn and Rahu share a house/sign in House {h} in this chart; the classical reading stresses patience, integrity and long-term karmic lessons."
            ),
            None => "Saturn and Rahu share a house/sign in this chart; the classical reading stresses patience, integrity and long-term karmic lessons.".to_string(),
        }
    } else {
        clip_card_text(&explanation, 240)
    };
    let mut summary_short = summary_short;
    if exceptions_apply {
        summary_short.push_str(
            " Classical exceptions/cancellation factors are present in this chart and reduce intensity.",
        );
    }

    let mut factors: Vec<InterpretationFactor> = vec![InterpretationFactor::new(
        "Status",
        status_label,
    )];
    if let Some(h) = ctx.house.filter(|h| (1..=12).contains(h)) {
        factors.push(InterpretationFactor::new(
            "Relevant house",
            format!("House {h}: {}", house_theme(h)),
        ));
    }
    if is_manglik {
        factors.push(InterpretationFactor::new(
            "Classical exceptions",
            if exceptions_apply {
                "Present in this chart"
            } else {
                "None flagged"
            },
        ));
    }
    if !ctx.conditions.is_empty() {
        factors.push(InterpretationFactor::new(
            "Pitru indicators",
            format!("{} classical condition(s) flagged", ctx.conditions.len()),
        ));
    }
    if let Some(nak) = ctx.moon_nakshatra.as_deref().filter(|s| !s.trim().is_empty()) {
        factors.push(InterpretationFactor::new("Moon nakshatra", nak.trim()));
    }
    factors.push(InterpretationFactor::new(
        "Chart basis",
        "Engine dosha flags and classical conditions for this chart",
    ));

    DoshaCard {
        key: key.to_string(),
        display_name: display_name.clone(),
        status: status.to_string(),
        status_label: status_label.to_string(),
        headline: format!("{display_name} — {status_label}"),
        summary_short,
        themes,
        factors,
        classical_reference: if explanation.trim().is_empty() {
            None
        } else {
            Some(explanation)
        },
        caution: card_caution(),
    }
}

/// Brief chart placement context for a planet used in dasha explanations.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct PlanetBrief {
    pub house: Option<u8>,
    pub sign: Option<String>,
    pub dignity: Option<String>,
    pub strength_ratio: Option<f64>,
    pub retrograde: bool,
    pub combust: bool,
}

fn brief_note(planet: &str, brief: Option<&PlanetBrief>) -> String {
    let Some(b) = brief else {
        return String::new();
    };
    let mut parts: Vec<String> = Vec::new();
    if let Some(h) = b.house.filter(|h| (1..=12).contains(h)) {
        let sign = b
            .sign
            .as_deref()
            .and_then(|s| find_sign(s).map(|x| x.full))
            .or(b.sign.as_deref());
        match sign {
            Some(s) => parts.push(format!("House {h} in {s}")),
            None => parts.push(format!("House {h}")),
        }
    }
    if let Some(d) = b.dignity.as_deref().filter(|d| !d.trim().is_empty()) {
        parts.push(format!("dignity {d}"));
    }
    if let Some(r) = b.strength_ratio.filter(|r| r.is_finite() && *r > 0.0) {
        parts.push(format!("Shadbala {r:.2}x required"));
    }
    if b.retrograde && !matches!(normalize_planet(planet), Some("Rahu") | Some("Ketu")) {
        parts.push("retrograde".to_string());
    }
    if b.combust {
        parts.push("combust".to_string());
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!(
            " In this chart {planet} is placed in {}; results manifest through that placement and its house lord.",
            parts.join(", ")
        )
    }
}

/// Plain-language interpretation of an active Mahadasha (+ optional Antardasha)
/// with optional actual chart placement context.
pub fn interpret_dasha_with_context(
    md_lord: &str,
    ad_lord: Option<&str>,
    md_brief: Option<&PlanetBrief>,
    ad_brief: Option<&PlanetBrief>,
) -> String {
    let md_k = planet_karakatva(md_lord);
    let md_note = brief_note(md_lord, md_brief);
    match ad_lord.filter(|s| !s.trim().is_empty()) {
        Some(ad) => {
            let ad_k = planet_karakatva(ad);
            let ad_note = brief_note(ad, ad_brief);
            format!(
                "{md_lord} Mahadasha focuses on {md_k}.{md_note} Under {ad} Antardasha, day-to-day events emphasize {ad_k}.{ad_note}"
            )
        }
        None => format!(
            "{md_lord} Mahadasha focuses on {md_k}.{md_note} Evaluate {md_lord}'s house placement, dignity, and aspects in D1 and D9 for exact life areas."
        ),
    }
}

/// Plain-language interpretation of an active Mahadasha (+ optional Antardasha).
pub fn interpret_dasha(md_lord: &str, ad_lord: Option<&str>) -> String {
    interpret_dasha_with_context(md_lord, ad_lord, None, None)
}

/// Card-ready interpretation of a Mahadasha (+ optional Antardasha) using
/// the actual placement context of the period lords.
#[derive(Debug, Clone, Serialize)]
pub struct DashaCard {
    pub md_lord: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ad_lord: Option<String>,
    pub headline: String,
    pub status_label: String,
    pub summary_short: String,
    pub themes: Vec<String>,
    pub factors: Vec<InterpretationFactor>,
    pub caution: String,
}

fn brief_house_sign(brief: Option<&PlanetBrief>) -> Option<String> {
    let b = brief?;
    let house = b.house.filter(|h| (1..=12).contains(h));
    let sign = b
        .sign
        .as_deref()
        .map(|s| find_sign(s).map(|x| x.full).unwrap_or(s));
    match (house, sign) {
        (Some(h), Some(s)) => Some(format!("House {h} in {s}")),
        (Some(h), None) => Some(format!("House {h}")),
        (None, Some(s)) => Some(format!("in {s}")),
        _ => None,
    }
}

fn brief_motion(brief: Option<&PlanetBrief>) -> Option<String> {
    let b = brief?;
    let mut parts: Vec<&str> = Vec::new();
    if b.retrograde {
        parts.push("Retrograde");
    }
    if b.combust {
        parts.push("Combust");
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(", "))
    }
}

fn add_brief_card_parts(
    label: &str,
    planet: &str,
    brief: Option<&PlanetBrief>,
    themes: &mut Vec<String>,
    factors: &mut Vec<InterpretationFactor>,
    summary_parts: &mut Vec<String>,
) {
    if let Some(placement) = brief_house_sign(brief) {
        push_theme(themes, format!("{label}: {placement}"));
        factors.push(InterpretationFactor::new(
            format!("{label} placement"),
            placement.clone(),
        ));
        summary_parts.push(format!(
            "In this chart, {planet} ({label}) is placed in {placement}."
        ));
    }
    let Some(b) = brief else { return };
    let ratio = b.strength_ratio.filter(|r| r.is_finite() && *r > 0.0);
    let dignity = b.dignity.as_deref().unwrap_or("").trim();
    if let Some(sentence) = dignity_sentence(dignity, ratio) {
        summary_parts.push(sentence);
    }
    if !dignity.is_empty() {
        factors.push(InterpretationFactor::new(
            format!("{label} dignity"),
            display_dignity(dignity),
        ));
    }
    if let Some(r) = ratio {
        factors.push(InterpretationFactor::new(
            format!("{label} Shadbala"),
            format!("{r:.2}× required ({})", strength_short_label(r)),
        ));
    }
    if let Some(motion) = brief_motion(brief) {
        push_theme(themes, motion.clone());
        factors.push(InterpretationFactor::new(format!("{label} motion"), motion));
    }
}

/// Compose a structured dasha card from actual chart placement briefs.
pub fn interpret_dasha_card(
    md_lord: &str,
    ad_lord: Option<&str>,
    md_brief: Option<&PlanetBrief>,
    ad_brief: Option<&PlanetBrief>,
) -> DashaCard {
    let md_k = planet_karakatva(md_lord);
    let ad = ad_lord.filter(|s| !s.trim().is_empty());
    let mut themes: Vec<String> = Vec::new();
    push_theme(&mut themes, md_lord);
    push_theme(&mut themes, "Mahadasha");
    let mut factors: Vec<InterpretationFactor> = vec![
        InterpretationFactor::new("Mahadasha lord", md_lord),
        InterpretationFactor::new("Mahadasha focus", md_k),
    ];
    let mut summary_parts = vec![format!("{md_lord} Mahadasha brings {md_k} into focus.")];
    add_brief_card_parts(
        "Mahadasha",
        md_lord,
        md_brief,
        &mut themes,
        &mut factors,
        &mut summary_parts,
    );
    if let Some(b) = md_brief {
        if let Some(h) = b.house.filter(|h| (1..=12).contains(h)) {
            push_theme(&mut themes, format!("House {h}: {}", house_theme(h)));
        }
    }
    if let Some(ad_name) = ad {
        let ad_k = planet_karakatva(ad_name);
        push_theme(&mut themes, ad_name);
        push_theme(&mut themes, "Antardasha");
        factors.push(InterpretationFactor::new("Antardasha lord", ad_name));
        factors.push(InterpretationFactor::new("Antardasha focus", ad_k));
        summary_parts.push(format!("{ad_name} Antardasha adds {ad_k}."));
        add_brief_card_parts(
            "Antardasha",
            ad_name,
            ad_brief,
            &mut themes,
            &mut factors,
            &mut summary_parts,
        );
        if let Some(b) = ad_brief {
            if let Some(h) = b.house.filter(|h| (1..=12).contains(h)) {
                push_theme(&mut themes, format!("House {h}: {}", house_theme(h)));
            }
        }
    } else if md_brief.is_none() {
        summary_parts.push(format!(
            "Check {md_lord}'s house placement and dignity in this chart for the specific life areas it activates."
        ));
    }

    DashaCard {
        md_lord: md_lord.to_string(),
        ad_lord: ad.map(str::to_string),
        headline: match ad {
            Some(ad_name) => format!("{md_lord} Mahadasha / {ad_name} Antardasha"),
            None => format!("{md_lord} Mahadasha"),
        },
        status_label: if ad.is_some() {
            "Mahadasha + Antardasha".into()
        } else {
            "Mahadasha".into()
        },
        summary_short: summary_parts.join(" "),
        themes,
        factors,
        caution: card_caution(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varga_house_meanings_vary_by_division() {
        let h7_d1 = house_meaning_for_varga("D1", 7);
        let h7_d10 = house_meaning_for_varga("D10", 7);
        let h7_d2 = house_meaning_for_varga("D2", 7);
        assert_ne!(h7_d1, h7_d10);
        assert_ne!(h7_d1, h7_d2);
        assert!(h7_d1.contains("marriage"));
        assert!(h7_d10.contains("clients"));
        assert!(h7_d2.contains("financial"));
    }

    #[test]
    fn planet_interpretation_reflects_modifiers_and_classical_data() {
        let out = interpret_planet(&PlanetPlacementInput {
            planet: "Jupiter".into(),
            sign: "Cn".into(),
            house: 9,
            varga: Some("D1".into()),
            dignity: Some("Exalted".into()),
            retrograde: true,
            combust: false,
            nakshatra: Some("Pushya".into()),
            pada: Some(2),
            strength_ratio: Some(1.3),
            conjunct_planets: vec!["Moon".into()],
            house_lord: Some("Moon".into()),
            house_lord_house: Some(7),
        });
        assert!(out.headline.contains("Cancer"));
        assert!(out.modifiers.iter().any(|m| m.contains("Exalted")));
        assert!(out.modifiers.iter().any(|m| m.contains("Retrograde")));
        assert!(out.modifiers.iter().any(|m| m.contains("Pushya")));
        assert!(out.modifiers.iter().any(|m| m.contains("Shadbala")));
        assert!(out.modifiers.iter().any(|m| m.contains("Conjunct Moon")));
        assert!(out.classical_house_reference.is_some());
        assert!(out.sign_traits.is_some());
    }

    #[test]
    fn classical_planet_in_house_matches_known_text() {
        let out = interpret_planet(&PlanetPlacementInput {
            planet: "Sun".into(),
            sign: "Ar".into(),
            house: 1,
            varga: Some("D1".into()),
            dignity: None,
            retrograde: false,
            combust: false,
            nakshatra: None,
            pada: None,
            strength_ratio: None,
            conjunct_planets: vec![],
            house_lord: None,
            house_lord_house: None,
        });
        let reference = out.classical_house_reference.unwrap();
        assert!(reference.contains("Strong moral nature"));
    }

    #[test]
    fn house_lord_interpretation_uses_actual_placement_and_reference() {
        let out = interpret_house_lord(&HouseLordInput {
            house: 10,
            sign: "Le".into(),
            lord: "Sun".into(),
            lord_house: Some(7),
            lord_sign: Some("Aq".into()),
            dignity: Some("Enemy".into()),
            retrograde: false,
            combust: false,
            strength_ratio: Some(1.08),
        });
        assert!(out.headline.contains("Lord of House 10"));
        assert!(out.summary.contains("Sun rules House 10"));
        assert!(out.classical_reference.is_some());
    }

    #[test]
    fn distinct_yogas_use_classical_results() {
        let gk = interpret_yoga("gaja_kesari_yoga", &["Jupiter".into(), "Moon".into()], None);
        let ba = interpret_yoga("Budhaditya Yoga", &["Sun".into(), "Mercury".into()], None);
        let harsha = interpret_yoga("harsha_yoga", &["Mars".into()], None);
        assert_ne!(gk, ba);
        assert_ne!(ba, harsha);
        assert!(gk.contains("famous") || gk.contains("Jupiter"));
        assert!(ba.contains("Mercury"));
        assert!(harsha.contains("6th lord"));
        let detailed = interpret_yoga_detailed("vesi_yoga", &["Mercury".into()], None);
        assert!(detailed.matched_classical_reference);
        assert!(!detailed.rule.is_empty());
        assert!(!detailed.result.is_empty());
    }

    #[test]
    fn dosha_ganda_moola_definition_is_accurate() {
        let text = interpret_dosha("ganda_moola", true);
        assert!(text.contains("Ashwini") || text.contains("Ganda Moola"));
        assert!(!text.to_ascii_lowercase().contains("water"));
        let manglik = interpret_dosha_with_context(
            "manglik",
            true,
            &DoshaContext {
                house: Some(7),
                exceptions: true,
                moon_nakshatra: None,
                conditions: Vec::new(),
            },
        );
        assert!(manglik.to_ascii_lowercase().contains("7"));
        assert!(manglik.to_ascii_lowercase().contains("exception"));
    }

    #[test]
    fn dosha_pitru_uses_chart_conditions() {
        let text = interpret_dosha_with_context(
            "pitru_dosha",
            true,
            &DoshaContext {
                conditions: vec![1, 3, 5],
                ..Default::default()
            },
        );
        assert!(text.to_ascii_lowercase().contains("indicators present"));
        assert!(text.contains("ninth house") || text.contains("conjunction"));
        assert!(!text.contains("<br"));
        let absent = interpret_dosha("pitru_dosha", false);
        assert!(absent.to_ascii_lowercase().contains("no pitru dosha"));
    }

    #[test]
    fn moon_sign_and_sign_properties_exist() {
        assert!(moon_sign_interpretation("Ta").is_some());
        assert!(sign_properties_json().get("Aries").is_some());
        assert!(sign_traits("Aries").is_some());
        assert!(!general_caution().is_empty());
    }

    #[test]
    fn dasha_context_mentions_chart_placement() {
        let out = interpret_dasha_with_context(
            "Jupiter",
            Some("Venus"),
            Some(&PlanetBrief {
                house: Some(9),
                sign: Some("Cancer".into()),
                dignity: Some("Exalted".into()),
                strength_ratio: Some(1.3),
                retrograde: false,
                combust: false,
            }),
            None,
        );
        assert!(out.contains("House 9"));
        assert!(out.contains("Exalted"));
        assert!(out.contains("Venus"));
    }

    #[test]
    fn planet_card_is_chart_specific_and_varga_aware() {
        let strong = interpret_planet(&PlanetPlacementInput {
            planet: "Jupiter".into(),
            sign: "Cn".into(),
            house: 9,
            varga: Some("D1".into()),
            dignity: Some("Exalted".into()),
            retrograde: false,
            combust: false,
            nakshatra: Some("Pushya".into()),
            pada: Some(2),
            strength_ratio: Some(1.3),
            conjunct_planets: vec!["Moon".into()],
            house_lord: Some("Moon".into()),
            house_lord_house: Some(7),
        });
        assert!(strong.card.summary_short.contains("House 9"));
        assert!(strong.card.summary_short.contains("Cancer"));
        assert!(strong.card.summary_short.contains("Exalted"));
        assert!(strong.card.summary_short.contains("Conjunct Moon"));
        assert!(strong.card.summary_short.contains("House lord Moon sits in House 7"));
        assert!(strong.card.status_label.contains("Exalted"));
        assert!(strong.card.themes.iter().any(|t| t == "Exalted"));
        assert!(strong
            .card
            .factors
            .iter()
            .any(|f| f.label == "Dignity" && f.value == "Exalted"));
        assert!(strong.card.classical_reference.is_some());

        let weak = interpret_planet(&PlanetPlacementInput {
            planet: "Jupiter".into(),
            sign: "Cp".into(),
            house: 3,
            varga: Some("D1".into()),
            dignity: Some("Debilitated".into()),
            retrograde: true,
            combust: false,
            nakshatra: None,
            pada: None,
            strength_ratio: Some(0.7),
            conjunct_planets: vec![],
            house_lord: None,
            house_lord_house: None,
        });
        assert_ne!(strong.card.summary_short, weak.card.summary_short);
        assert!(weak.card.summary_short.contains("Debilitated"));
        assert!(weak.card.summary_short.contains("below the classical requirement"));
        assert!(weak.card.themes.iter().any(|t| t == "Retrograde"));
        assert!(weak
            .card
            .themes
            .iter()
            .any(|t| t == "Developing Shadbala"));

        let varga = interpret_planet(&PlanetPlacementInput {
            planet: "Venus".into(),
            sign: "Li".into(),
            house: 5,
            varga: Some("D9".into()),
            dignity: Some("Own".into()),
            retrograde: false,
            combust: false,
            nakshatra: None,
            pada: None,
            strength_ratio: Some(1.1),
            conjunct_planets: vec![],
            house_lord: None,
            house_lord_house: None,
        });
        assert!(varga.card.summary_short.contains("D9"));
        assert!(varga.card.classical_reference.is_none());
        assert!(varga.card.factors.iter().any(|f| f.label == "Varga lens"));
        assert!(varga.card.themes.iter().any(|t| t == "D9 lens"));
    }

    #[test]
    fn house_and_lord_cards_reflect_actual_placements() {
        let house = interpret_house_card(&HouseCardInput {
            house: 10,
            sign: "Le".into(),
            varga: Some("D1".into()),
            lord: "Sun".into(),
            lord_house: Some(7),
            lord_sign: Some("Aq".into()),
            lord_dignity: Some("Enemy".into()),
            lord_retrograde: false,
            lord_combust: false,
            lord_strength_ratio: Some(0.9),
            occupants: vec!["Saturn".into()],
        });
        assert!(house.card.summary_short.contains("Sun rules this house"));
        assert!(house.card.summary_short.contains("House 7"));
        assert!(house.card.summary_short.contains("Saturn"));
        assert_eq!(house.occupants, vec!["Saturn".to_string()]);
        assert!(house.card.status_label.starts_with("Lord:"));
        assert!(house.card.factors.iter().any(|f| f.label == "Ruling lord"));
        assert!(house.card.classical_reference.is_some());

        let lord = interpret_house_lord(&HouseLordInput {
            house: 10,
            sign: "Le".into(),
            lord: "Sun".into(),
            lord_house: Some(7),
            lord_sign: Some("Aq".into()),
            dignity: Some("Enemy".into()),
            retrograde: false,
            combust: false,
            strength_ratio: Some(1.08),
        });
        assert!(lord.card.summary_short.contains("Sun rules House 10"));
        assert!(lord.card.summary_short.contains("House 7"));
        assert!(lord.card.factors.iter().any(|f| f.label == "Lord placement"));
    }

    #[test]
    fn yoga_dosha_dasha_and_moon_cards_are_structured() {
        let yoga = interpret_yoga_detailed("gaja_kesari_yoga", &["Jupiter".into(), "Moon".into()], None);
        assert!(yoga.card.summary_short.contains("Jupiter"));
        assert!(yoga.card.themes.iter().any(|t| t == "Classical rule matched"));
        assert!(yoga.card.factors.iter().any(|f| f.label == "Formation rule"));
        assert!(yoga.card.classical_reference.is_some());

        let manglik = interpret_dosha_card(
            "manglik",
            true,
            &DoshaContext {
                house: Some(7),
                exceptions: true,
                ..Default::default()
            },
        );
        assert_eq!(manglik.status, "present_with_exceptions");
        assert!(manglik.summary_short.contains("House 7"));
        assert!(manglik.summary_short.contains("exceptions"));
        assert!(manglik.factors.iter().any(|f| f.label == "Classical exceptions"));

        let pitru = interpret_dosha_card(
            "pitru_dosha",
            true,
            &DoshaContext {
                conditions: vec![1, 3, 5],
                ..Default::default()
            },
        );
        assert!(pitru.summary_short.contains("Classical Pitru indicators"));
        assert!(pitru.factors.iter().any(|f| f.label == "Pitru indicators"));

        let absent = interpret_dosha_card("ghata", false, &DoshaContext::default());
        assert_eq!(absent.status, "not_present");
        assert!(absent.summary_short.contains("not triggered"));

        let dasha = interpret_dasha_card(
            "Jupiter",
            Some("Venus"),
            Some(&PlanetBrief {
                house: Some(9),
                sign: Some("Cancer".into()),
                dignity: Some("Exalted".into()),
                strength_ratio: Some(1.3),
                retrograde: false,
                combust: false,
            }),
            None,
        );
        assert!(dasha.headline.contains("Jupiter"));
        assert!(dasha.summary_short.contains("House 9"));
        assert!(dasha.summary_short.contains("Venus Antardasha"));
        assert!(dasha.factors.iter().any(|f| f.label == "Mahadasha placement"));

        let moon = moon_sign_interpretation("Taurus").expect("moon sign data");
        let card = moon.get("card").expect("moon sign card");
        assert!(card.get("summary_short").and_then(Value::as_str).is_some());
        assert!(!card
            .get("themes")
            .and_then(Value::as_array)
            .map(|a| a.is_empty())
            .unwrap_or(true));
    }

    #[test]
    fn yoga_priority_grouping_and_chart_strength_notes() {
        let raja = interpret_yoga_detailed(
            "neecha_bhanga_raja_yoga",
            &["Jupiter".into()],
            None,
        );
        assert_eq!(raja.category, "Raja Yoga");
        assert_eq!(raja.tier, "raja");
        assert!(!raja.is_variant);
        assert!(raja.matched_classical_reference);

        let mahapurusha = interpret_yoga_detailed("hamsa_yoga", &["Jupiter".into()], None);
        assert_eq!(mahapurusha.category, "Pancha Mahapurusha");
        assert_eq!(mahapurusha.tier, "major");

        let notable = interpret_yoga_detailed("gaja_kesari_yoga", &["Jupiter".into()], None);
        assert_eq!(notable.tier, "major");

        let nabhasa = interpret_yoga_detailed("paasa_yoga", &["Sun".into()], None);
        assert_eq!(nabhasa.category, "Nabhasa / Pattern");
        assert_eq!(nabhasa.tier, "pattern");

        let variant = interpret_yoga_detailed("dharidhra_yoga_144", &["Sun".into()], None);
        assert!(variant.is_variant);
        assert_eq!(variant.tier, "variant");
        assert_eq!(variant.group_key, "dharidhra_yoga");
        assert!(variant.group_title.contains("Dharidhra"));

        let affliction = interpret_yoga_detailed("matrunasa_yoga_198", &["Moon".into()], None);
        assert_eq!(affliction.category, "Arishta / Affliction");
        assert_eq!(affliction.tier, "variant");

        let minor = interpret_yoga_detailed("vesi_yoga", &["Mercury".into()], None);
        assert_eq!(minor.tier, "minor");

        let briefs = vec![
            (
                "Jupiter".to_string(),
                PlanetBrief {
                    house: Some(9),
                    sign: Some("Cancer".into()),
                    dignity: Some("Exalted".into()),
                    strength_ratio: Some(1.3),
                    retrograde: false,
                    combust: false,
                },
            ),
            (
                "Sun".to_string(),
                PlanetBrief {
                    house: Some(6),
                    sign: Some("Libra".into()),
                    dignity: Some("Debilitated".into()),
                    strength_ratio: Some(0.7),
                    retrograde: false,
                    combust: true,
                },
            ),
        ];
        let strong = interpret_yoga_with_briefs(
            "hamsa_yoga",
            &["Jupiter".into()],
            None,
            &briefs,
        );
        assert!(strong.strength_note.contains("strong dignity/Shadbala: Jupiter"));
        assert!(strong.cancellation_note.is_none());
        assert!(strong
            .card
            .factors
            .iter()
            .any(|f| f.label == "Chart strength (our analysis)"));

        let weak = interpret_yoga_with_briefs(
            "gaja_kesari_yoga",
            &["Jupiter".into(), "Sun".into()],
            None,
            &briefs,
        );
        assert!(weak.strength_note.contains("Jupiter"));
        assert!(weak.strength_note.contains("weak or debilitated: Sun"));
        assert!(weak.strength_note.contains("combust: Sun"));
        assert!(weak.cancellation_note.is_some());
        assert!(weak
            .card
            .factors
            .iter()
            .any(|f| f.label == "Chart-strength caution (our analysis)"));
    }
}
