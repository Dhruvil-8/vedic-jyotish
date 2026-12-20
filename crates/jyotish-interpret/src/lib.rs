// SPDX-License-Identifier: AGPL-3.0-or-later
//! Deterministic classical Parashari / BPHS interpretation engine.
//!
//! Shared across REST, MCP, Web WASM, and Android FFI so every platform
//! renders consistent, rule-grounded explanations with zero duplication.
//! Every explanation is composed dynamically from the actual calculated
//! planet, sign, house, dignity, motion/combustion, active divisional
//! chart (varga), yoga rule, dosha status, or dasha lord.

use serde::{Deserialize, Serialize};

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

fn find_sign(name: &str) -> Option<&'static SignInfo> {
    let key = name.trim().to_ascii_lowercase();
    SIGNS.iter().find(|s| {
        s.full.eq_ignore_ascii_case(&key) || s.abbr.eq_ignore_ascii_case(&key)
    })
}

/// Natural karakatva (signification) of each graha.
pub fn planet_karakatva(planet: &str) -> &'static str {
    match planet.trim().to_ascii_lowercase().as_str() {
        "sun" | "surya" => "soul, vitality, confidence, authority, and father",
        "moon" | "chandra" => "mind, emotions, comfort, intuition, and mother",
        "mars" | "mangala" | "kuja" => "energy, courage, drive, siblings, and decisive action",
        "mercury" | "budha" => "intellect, speech, learning, commerce, and analysis",
        "jupiter" | "guru" | "brihaspati" => "wisdom, dharma, fortune, teachers, children, and expansion",
        "venus" | "shukra" | "sukra" => "relationships, harmony, aesthetics, comfort, and prosperity",
        "saturn" | "shani" | "sani" => "discipline, longevity, karma, patience, work, and lasting structure",
        "rahu" => "worldly ambition, unconventional paths, innovation, and intense desires",
        "ketu" => "detachment, spiritual insight, research, and innate past-life skill",
        _ => "chart significations associated with this body",
    }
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
        "D30" => "Trimsamsa (D30): arishthas, karmic trials, weaknesses, and subtle health patterns.",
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
        ("D2", 1) => "your personal earning drive and financial self-image",
        ("D2", 2) => "accumulated savings, family wealth, and value of speech",
        ("D2", 7) => "financial partnerships and money via spouse or clients",
        ("D2", 11) => "cash flow, income gains, and wealth networks",
        // D9 Navamsa (Dharma & Marriage)
        ("D9", 1) => "your inner dharma, core character, and post-30 direction",
        ("D9", 4) => "emotional harmony and inner peace within married life",
        ("D9", 5) => "devotion, creative merit, and harmony with children",
        ("D9", 7) => "spouse's nature, marriage bond, and long-term partnership",
        ("D9", 9) => "higher dharma, spiritual mentors, and maturing fortune",
        ("D9", 10) => "dharmic vocation and righteous contribution in society",
        // D10 Dasamsa (Career)
        ("D10", 1) => "your professional identity, initiative, and public presence",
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
        ("D7", 1) => "your creative nature and approach to parenting",
        ("D7", 5) => "first child, creative fruits, and joy from progeny",
        ("D7", 7) => "second child and partnership in raising a family",
        ("D7", 9) => "lineage continuity, blessings, and third child",
        // D12 Dwadasamsa (Parents/Ancestors)
        ("D12", 1) => "traits inherited directly from your family line",
        ("D12", 4) => "mother's nature, support, and maternal heritage",
        ("D12", 9) => "father's nature, values, and paternal heritage",
        // D24 Siddhamsa (Education)
        ("D24", 1) => "learning style, curiosity, and academic focus",
        ("D24", 4) => "foundational education, memory, and study environment",
        ("D24", 5) => "intelligence, exams, and applied analytical skill",
        ("D24", 9) => "higher education, research, and teachers",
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
}

/// Compose a truthful, rule-based interpretation for a planet in a given varga/sign/house.
pub fn interpret_planet(input: &PlanetPlacementInput) -> PlanetInterpretation {
    let varga = input.varga.as_deref().unwrap_or("D1").to_ascii_uppercase();
    let sign_info = find_sign(&input.sign);
    let sign_label = sign_info.map(|s| s.full).unwrap_or(input.sign.as_str());
    let karaka = planet_karakatva(&input.planet);
    let h_mean = house_meaning_for_varga(&varga, input.house);
    let h_cat = house_category(input.house);

    let mut modifiers = Vec::new();
    if let Some(d) = input.dignity.as_deref().filter(|d| !d.trim().is_empty()) {
        let dl = d.to_ascii_lowercase();
        if dl.contains("exalt") {
            modifiers.push(format!("Exalted ({d}): expresses {karaka} with high clarity and strength."));
        } else if dl.contains("own") || dl.contains("moolatrikona") || dl.contains("swakshetra") {
            modifiers.push(format!("Strong dignity ({d}): self-reliant and steady expression in {sign_label}."));
        } else if dl.contains("debilit") {
            modifiers.push(format!("Debilitated ({d}): results mature through patience, learning, and any Neecha Bhanga cancellation."));
        } else if dl.contains("friend") {
            modifiers.push(format!("Friendly sign ({d}): supportive environment from sign lord."));
        } else if dl.contains("enemy") {
            modifiers.push(format!("Inimical sign ({d}): requires extra conscious balance with the sign lord's themes."));
        }
    }
    if input.retrograde && !matches!(input.planet.to_ascii_lowercase().as_str(), "rahu" | "ketu") {
        modifiers.push("Retrograde (Vakri): intensifies and internalizes this planet's themes; results often ripen through review or second attempts.".to_string());
    }
    if input.combust {
        modifiers.push("Combust (Asta): close to the Sun, so outward expression blends with ego/authority or works quietly behind the scenes.".to_string());
    }
    if let Some(nak) = input.nakshatra.as_deref().filter(|n| !n.trim().is_empty()) {
        let pada_str = input.pada.map(|p| format!(" (Pada {p})")).unwrap_or_default();
        modifiers.push(format!("Placed in {nak}{pada_str} nakshatra, coloring the psychological tone."));
    }

    let sign_flavor = sign_info
        .map(|s| format!("{} ({} • {}, lord: {})", s.flavor, s.element, s.quality, s.lord))
        .unwrap_or_else(|| sign_label.to_string());

    let headline = format!(
        "{} in {} • House {} ({})",
        input.planet, sign_label, input.house, varga
    );
    let summary = format!(
        "In {}, {} signifies {}. Placed in House {} ({}), it directs those themes toward {}. Through {}, this energy tends to feel {}.",
        varga, input.planet, karaka, input.house, h_cat, h_mean, sign_label, sign_flavor
    );

    PlanetInterpretation {
        planet: input.planet.clone(),
        varga,
        sign: sign_label.to_string(),
        house: input.house,
        house_category: h_cat,
        headline,
        summary,
        modifiers,
    }
}

/// Classical interpretation for a detected yoga using its actual name, planets, and description.
pub fn interpret_yoga(name: &str, planets: &[String], raw_description: Option<&str>) -> String {
    let n = name.to_ascii_lowercase();
    let pl_note = if planets.is_empty() {
        String::new()
    } else {
        format!(" Formed by: {}.", planets.join(", "))
    };
    let core = if n.contains("gaja") && n.contains("kesari") {
        "Jupiter in a kendra (1/4/7/10) from the Moon: classical BPHS indicator of wisdom, respected standing, and steady recovery from setbacks."
    } else if (n.contains("budha") && n.contains("aditya")) || n.contains("budhaditya") || n.contains("nipuna") {
        "Sun and Mercury together: sharpens intellect, analysis, writing, and practical judgment (strongest when Mercury is not tightly combust)."
    } else if n.contains("hamsa") {
        "Pancha Mahapurusha Yoga (Jupiter in own/exalted sign in a kendra): favors integrity, teaching, wisdom, and honorable reputation."
    } else if n.contains("malavya") {
        "Pancha Mahapurusha Yoga (Venus in own/exalted sign in a kendra): favors artistic taste, comfort, diplomacy, and harmonious partnerships."
    } else if n.contains("ruchaka") {
        "Pancha Mahapurusha Yoga (Mars in own/exalted sign in a kendra): gives courage, decisive leadership, stamina, and protective drive."
    } else if n.contains("bhadra") {
        "Pancha Mahapurusha Yoga (Mercury in own/exalted sign in a kendra): enhances scholarship, eloquence, strategy, and commercial acumen."
    } else if n.contains("sasa") || n.contains("shasha") {
        "Pancha Mahapurusha Yoga (Saturn in own/exalted sign in a kendra): builds enduring authority, discipline, patience, and large-scale responsibility."
    } else if n.contains("raja") || n.contains("raj ") || n == "raj" {
        "Connection between kendra (action) and trikona (dharma/fortune) lords: amplifies rise in status, responsibility, and public influence."
    } else if n.contains("dhana") {
        "Link between wealth houses (2nd/11th) and trines (1st/5th/9th): supports earning capacity and long-term resource accumulation."
    } else if n.contains("harsha") {
        "Viparita Raja Yoga (6th lord in 6/8/12): turns competition, health hurdles, or daily challenges into resilience and victory."
    } else if n.contains("sarala") {
        "Viparita Raja Yoga (8th lord in 6/8/12): builds fearlessness, research depth, and steady gains through sudden transitions."
    } else if n.contains("vimala") {
        "Viparita Raja Yoga (12th lord in 6/8/12): encourages financial independence, disciplined spending, and quiet inner peace."
    } else if n.contains("viparita") || n.contains("vipreet") {
        "Dusthana lord placed in another dusthana (6/8/12): classical reversal pattern where adversity creates unexpected strength."
    } else if n.contains("neecha") && n.contains("bhanga") {
        "Cancellation of planetary debilitation: early friction around that planet converts into standout capability and late-blooming mastery."
    } else if n.contains("chandra") && n.contains("mangala") {
        "Moon and Mars combined: fuels drive, emotional intensity, enterprise, and quick action."
    } else if n.contains("adhi") {
        "Benefics in the 6th, 7th, and 8th from Moon/Lagna: protects stability, comforts, and leadership standing."
    } else if n.contains("sunafa") {
        "Planet (other than Sun) in the 2nd from Moon: encourages self-made wealth, resourcefulness, and independent judgment."
    } else if n.contains("anafa") {
        "Planet (other than Sun) in the 12th from Moon: supports composure, reflection, good conduct, and inner restraint."
    } else if n.contains("durudhara") || n.contains("durdhura") {
        "Planets flanking both sides (2nd and 12th) of Moon: balances action with reflection and supports steady material stability."
    } else if n.contains("kemadruma") {
        "Moon without planets in adjacent 2nd/12th signs: fosters emotional self-reliance (often cancelled when planets occupy kendras)."
    } else if n.contains("shakata") {
        "Jupiter in the 6th, 8th, or 12th from Moon: brings periodic cycles of ups and downs that cultivate adaptability."
    } else if n.contains("amala") {
        "Benefic in the 10th from Lagna or Moon: favors ethical reputation, clean conduct, and lasting goodwill in career."
    } else if n.contains("vasumati") || n.contains("vasumathi") {
        "Benefics in Upachaya houses (3/6/10/11): indicates wealth and competence growing steadily through personal effort."
    } else if n.contains("saraswati") {
        "Jupiter, Venus, and Mercury well-placed in kendras/trikonas/2nd: classic combination for learning, arts, writing, and eloquence."
    } else if n.contains("lakshmi") {
        "Strong Lagna lord linked with 9th lord: classical prosperity, fortune, and supportive resources."
    } else if n.contains("veshi") || n.contains("vesi") {
        "Planet (other than Moon) in the 2nd from Sun: supports balanced speech, steady purpose, and truthful focus."
    } else if n.contains("vashi") || n.contains("vosi") {
        "Planet (other than Moon) in the 12th from Sun: gives quiet skill, behind-the-scenes strength, and thoughtful planning."
    } else if n.contains("ubhayachari") {
        "Planets on both sides (2nd and 12th) of Sun: encourages diplomacy, balanced authority, and well-rounded character."
    } else if n.contains("parvata") {
        "Benefics in kendras with clean 6th/8th: promotes steady rise, generosity, and respected social position."
    } else if n.contains("kahala") {
        "4th and 9th lords in mutual kendras with strong Lagna lord: gives determination, leadership energy, and bold initiative."
    } else if n.contains("chamara") {
        "Exalted Lagna lord in kendra aspected by Jupiter (or two benefics in 7/9/10): favors learning, honor, and articulate speech."
    } else if n.contains("shankha") {
        "5th and 6th lords in mutual kendras with strong Lagna lord: fosters calm perseverance, learning, and family comfort."
    } else if n.contains("bheri") {
        "Venus, Lagna lord, and Jupiter in kendras with strong 9th lord: classical sign of fortune, vitality, and generous nature."
    } else if n.contains("mridanga") {
        "Planets in own/exalted signs in kendras/trikonas with strong Lagna lord: elevates dignity and enduring public regard."
    } else if n.contains("kala") && n.contains("sarpa") {
        "All seven classical planets placed on one side of the Rahu–Ketu axis: concentrates focus into strong ambition and decisive turns."
    } else if n.contains("guru") && n.contains("chandala") {
        "Jupiter conjunct Rahu: blends idealism with unconventional questioning; thrives with grounded ethics and discernment."
    } else if n.contains("grahan") || n.contains("eclipse") {
        "Sun or Moon closely conjoined with Rahu/Ketu: heightens sensitivity, intuition, and intense focus around that house."
    } else if n.contains("shrapit") {
        "Saturn and Rahu conjoined: emphasizes patience, integrity, and steady effort before durable rewards mature."
    } else if let Some(raw) = raw_description.filter(|r| !r.trim().is_empty()) {
        return format!("{raw}{pl_note} Strongest during the Dashas of participating planets.");
    } else {
        return format!(
            "Classical yoga ({name}) linking specific houses and lords.{pl_note} Its results become most noticeable during the Dasha/Antardasha of the involved planets."
        );
    };
    format!("{core}{pl_note}")
}

/// Classical interpretation for a dosha check including practical balance note.
pub fn interpret_dosha(key: &str, present: bool) -> String {
    let k = key.to_ascii_lowercase();
    let base = if k.contains("manglik") || k.contains("mangal") || k.contains("kuja") {
        "Mars in houses 1, 2, 4, 7, 8, or 12 (from Lagna/Moon/Venus). Adds energy and passion in partnerships; classical texts check sign/house exceptions and both partners' charts."
    } else if k.contains("kala") && k.contains("sarpa") {
        "All seven classical planets hemmed between Rahu and Ketu. Channels energy into intense focus and strong ambition."
    } else if k.contains("guru") && k.contains("chandala") {
        "Jupiter conjunct Rahu. Mixes traditional wisdom with unconventional questioning — best balanced with clear mentors and values."
    } else if k.contains("pitra") || k.contains("pitru") {
        "Affliction involving Sun, 9th house, or Rahu–Sun link. Points to family lineage duties, respect for elders, and gratitude practices."
    } else if k.contains("kemadruma") {
        "Moon without planets in adjacent 2nd/12th signs. Encourages emotional self-reliance and grounding routines."
    } else if k.contains("sade") {
        "Saturn transiting 12th, 1st, and 2nd signs from natal Moon (~7.5 years). Calls for patience, structure, and steady long-term effort."
    } else if k.contains("gand") {
        "Planet near a water–fire sign junction (end of Cn/Sc/Pi or start of Ar/Le/Sg). Marks deeply transformative, sensitive themes."
    } else if k.contains("shrapit") {
        "Saturn conjunct Rahu. Tests persistence and honesty before long-term stability takes root."
    } else {
        "Traditional Vedic chart check indicating an area for conscious awareness and balance."
    };
    if present {
        format!("Present — {base}")
    } else {
        format!("Not triggered — {base}")
    }
}

/// Plain-language interpretation of an active Mahadasha (+ optional Antardasha).
pub fn interpret_dasha(md_lord: &str, ad_lord: Option<&str>) -> String {
    let md_k = planet_karakatva(md_lord);
    match ad_lord.filter(|s| !s.trim().is_empty()) {
        Some(ad) => {
            let ad_k = planet_karakatva(ad);
            format!(
                "{md_lord} Mahadasha focuses on {md_k}. Under {ad} Antardasha, day-to-day events emphasize {ad_k}."
            )
        }
        None => format!(
            "{md_lord} Mahadasha focuses on {md_k}. Evaluate {md_lord}'s house placement, dignity, and aspects in D1 and D9 for exact life areas."
        ),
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
    fn planet_interpretation_reflects_modifiers() {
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
        });
        assert!(out.headline.contains("Cancer"));
        assert!(out.modifiers.iter().any(|m| m.contains("Exalted")));
        assert!(out.modifiers.iter().any(|m| m.contains("Retrograde")));
        assert!(out.modifiers.iter().any(|m| m.contains("Pushya")));
    }

    #[test]
    fn distinct_yogas_return_distinct_explanations() {
        let gk = interpret_yoga("Gaja Kesari Yoga", &["Jupiter".into(), "Moon".into()], None);
        let ba = interpret_yoga("Budhaditya Yoga", &["Sun".into(), "Mercury".into()], None);
        let harsha = interpret_yoga("Harsha Yoga", &["Mars".into()], None);
        assert_ne!(gk, ba);
        assert_ne!(ba, harsha);
        assert!(gk.contains("Jupiter"));
        assert!(ba.contains("Mercury"));
        assert!(harsha.contains("6th lord"));
    }
}
