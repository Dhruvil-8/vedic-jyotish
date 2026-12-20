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
    obj.insert("sign".into(), json!(SIGNS[idx - 1].full));
    obj.insert(
        "source".into(),
        json!("Classical Janma Rasi general tendencies (PyJHora language resource)"),
    );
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

    PlanetInterpretation {
        planet: input.planet.clone(),
        varga,
        sign: sign_label.to_string(),
        house,
        house_category: h_cat,
        headline,
        summary,
        modifiers,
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

    HouseLordInterpretation {
        house,
        sign: sign_label.to_string(),
        lord,
        lord_house,
        lord_sign: lord_sign_label,
        headline,
        summary,
        modifiers,
        classical_reference,
        sign_traits: traits,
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
        return YogaInterpretation {
            key: name.to_string(),
            title,
            rule,
            result,
            explanation,
            planets: planets.to_vec(),
            matched_classical_reference: true,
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
    YogaInterpretation {
        key: name.to_string(),
        title: prettify_key(name),
        rule,
        result,
        explanation,
        planets: planets.to_vec(),
        matched_classical_reference: false,
    }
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
                        if lower.contains(&target) || (target == "revati" && lower.contains("rewati")) {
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

/// Brief chart placement context for a planet used in dasha explanations.
#[derive(Debug, Clone, Default)]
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
}
