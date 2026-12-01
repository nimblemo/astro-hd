use serde::Deserialize;
use std::collections::HashMap;

/// Gate structure
#[derive(Debug, Deserialize, Clone)]
pub struct GateData {
    pub name: String,
    pub description: String,
    pub lines: HashMap<String, String>,
    #[serde(default)]
    pub crosses: Vec<String>,
    #[serde(default)]
    pub center: Option<String>,
    #[serde(default)]
    pub across: Option<u8>,
    #[serde(default)]
    pub fear: Option<String>,
    #[serde(default)]
    pub sexuality: Option<String>,
    #[serde(default)]
    pub love: Option<String>,
    #[serde(default)]
    pub business: Option<String>,
    #[serde(default)]
    pub circuit: Option<String>,
    #[serde(rename = "subCircuit")]
    #[serde(default)]
    pub sub_circuit: Option<String>,
    #[serde(rename = "geneKey")]
    #[serde(default)]
    pub gene_key: Option<GeneKeyData>,
}

/// Gene Keys aspect (Shadow, Gift or Siddhi)
#[derive(Debug, Deserialize, Clone)]
pub struct GeneKeyAspect {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

/// Gene Keys shadow with its suppressed and reactive expressions
#[derive(Debug, Deserialize, Clone)]
pub struct GeneKeyShadow {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub suppressed: Option<GeneKeyAspect>,
    #[serde(default)]
    pub reactive: Option<GeneKeyAspect>,
}

/// Gene Keys data (64 Keys) for a gate
#[derive(Debug, Deserialize, Clone)]
pub struct GeneKeyData {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub shadow: Option<GeneKeyShadow>,
    #[serde(default)]
    pub gift: Option<GeneKeyAspect>,
    #[serde(default)]
    pub siddhi: Option<GeneKeyAspect>,
    #[serde(default)]
    pub partner: Option<u8>,
}

/// Channel structure
#[derive(Debug, Deserialize, Clone)]
pub struct ChannelData {
    #[serde(default)]
    pub name: Option<String>,
    pub description: String,
    #[serde(default)]
    pub circuit: Option<String>,
    #[serde(rename = "subCircuit")]
    #[serde(default)]
    pub sub_circuit: Option<String>,
}

/// Meta-object (profiles, crosses, etc.)
#[derive(Debug, Deserialize, Clone)]
pub struct MetaObject {
    pub name: String,
    pub description: String,
}

/// Type reference: mechanics plus the behavioral markers used in a reading.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct TypeData {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub signature: String,
    #[serde(default)]
    pub not_self: String,
    #[serde(default)]
    pub aura: String,
    #[serde(default)]
    pub strategy_short: String,
    #[serde(default)]
    pub population_share: String,
}

/// Generic line archetype (1–6) reused by profiles and gate lines.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct LineData {
    pub name: String,
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub not_self: String,
}

/// Authority reference with the practical decision frame.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct AuthorityData {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub timeframe: String,
    #[serde(default)]
    pub questions: Vec<String>,
    #[serde(default)]
    pub avoid: String,
}

/// Meaning of a planet inside an activation.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct PlanetData {
    pub name: String,
    #[serde(default)]
    pub meaning: String,
}

/// One incarnation cross: name, four gates, angle and quarter.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct CrossData {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub gates: Vec<u8>,
    #[serde(default)]
    pub angle: String,
    #[serde(default)]
    pub quarter: String,
    /// Where the cross geometry was taken from.
    #[serde(default)]
    pub source: String,
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct SubCircuitMeta {
    pub name: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct CircuitMeta {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub sub_circuits: HashMap<String, SubCircuitMeta>,
}

/// Center data from DB
#[derive(Debug, Deserialize, Clone)]
pub struct CenterData {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub defined_meaning: String,
    #[serde(default)]
    pub open_meaning: String,
    #[serde(default)]
    pub not_self: String,
    #[serde(default)]
    pub biology: String,
    #[serde(default)]
    pub center_type: String,
    #[serde(default)]
    pub gates: Vec<u8>,
    pub normal: String,
    pub distorted: String,
}

/// PHS Block (Colors/Tones)
#[derive(Debug, Deserialize, Clone)]
pub struct PhsBlock {
    #[serde(default)]
    pub colors: HashMap<String, String>,
    #[serde(default)]
    pub tones: HashMap<String, String>,
}

/// Main database structure
#[derive(Debug, Deserialize)]
pub struct HdDatabase {
    pub gates: HashMap<String, GateData>,
    pub channels: HashMap<String, ChannelData>,
    pub centers: HashMap<String, CenterData>,
    pub types: HashMap<String, TypeData>,
    pub profiles: HashMap<String, MetaObject>,
    #[serde(default)]
    pub lines: HashMap<String, LineData>,
    #[serde(default)]
    pub strategies: HashMap<String, String>,
    pub authorities: HashMap<String, AuthorityData>,
    #[serde(default)]
    pub planets: HashMap<String, PlanetData>,
    #[serde(default)]
    pub fears: HashMap<String, String>,
    #[serde(default)]
    pub motivation: Option<PhsBlock>,
    #[serde(default)]
    pub environment: Option<PhsBlock>,
    #[serde(default)]
    pub diet: Option<PhsBlock>,
    #[serde(default)]
    pub vision: Option<PhsBlock>,
    #[serde(default)]
    pub crosses: HashMap<String, CrossData>,
    #[serde(default)]
    pub circuits: HashMap<String, CircuitMeta>,
    /// Definition types: none, single, split, triple_split, quadruple_split.
    #[serde(default)]
    pub definitions: HashMap<String, MetaObject>,
}

/// Line text of a Venus Sequence sphere (1–6).
#[derive(Debug, Deserialize, Clone, Default)]
pub struct VenusLineData {
    pub name: String,
    #[serde(default)]
    pub shadow: Option<String>,
    #[serde(default)]
    pub gift: Option<String>,
    #[serde(default)]
    pub description: String,
}

/// One of the six Venus Sequence spheres.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct VenusSphereData {
    pub name: String,
    pub step_title: String,
    /// Planet as an `HdPlanet` name, e.g. "Earth" or "Venus".
    pub planet: String,
    /// "personality" or "design".
    pub side: String,
    pub moment: String,
    pub question: String,
    pub description: String,
    #[serde(default)]
    pub lines: HashMap<String, VenusLineData>,
}

/// A constant passage between two Venus spheres.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct VenusPassageData {
    pub title: String,
    pub kind: String,
    #[serde(default)]
    pub gates: Vec<u8>,
    pub description: String,
}

/// Practice notes shared by every Venus Sequence.
#[derive(Debug, Deserialize, Clone, Default)]
pub struct VenusPracticeData {
    pub phases: String,
    pub phases_description: String,
    pub description: String,
}

/// Venus Sequence reference data (spheres, lines, passages).
#[derive(Debug, Deserialize, Clone, Default)]
pub struct VenusSequenceData {
    #[serde(default)]
    pub spheres: HashMap<String, VenusSphereData>,
    #[serde(default)]
    pub passages: HashMap<String, VenusPassageData>,
    #[serde(default)]
    pub practice: Option<VenusPracticeData>,
}

use once_cell::sync::Lazy;

// Embed all three databases
const DB_JSON_RU: &str = include_str!("../../data/gates_database_ru.json");
const DB_JSON_EN: &str = include_str!("../../data/gates_database_en.json");
const DB_JSON_ES: &str = include_str!("../../data/gates_database_es.json");
const VENUS_JSON_RU: &str = include_str!("../../data/venus_sequence_ru.json");
const VENUS_JSON_EN: &str = include_str!("../../data/venus_sequence_en.json");
const VENUS_JSON_ES: &str = include_str!("../../data/venus_sequence_es.json");

static DB_RU: Lazy<HdDatabase> = Lazy::new(|| {
    serde_json::from_str(DB_JSON_RU).expect("Failed to parse embedded gates_database_ru.json")
});
static DB_EN: Lazy<HdDatabase> = Lazy::new(|| {
    serde_json::from_str(DB_JSON_EN).expect("Failed to parse embedded gates_database_en.json")
});
static DB_ES: Lazy<HdDatabase> = Lazy::new(|| {
    serde_json::from_str(DB_JSON_ES).expect("Failed to parse embedded gates_database_es.json")
});

/// Get database by language code
pub fn get_database(lang: &str) -> &'static HdDatabase {
    match lang {
        "en" => &DB_EN,
        "es" => &DB_ES,
        _ => &DB_RU,
    }
}

static VENUS_RU: Lazy<VenusSequenceData> = Lazy::new(|| {
    serde_json::from_str(VENUS_JSON_RU).expect("Failed to parse embedded venus_sequence_ru.json")
});
static VENUS_EN: Lazy<VenusSequenceData> = Lazy::new(|| {
    serde_json::from_str(VENUS_JSON_EN).expect("Failed to parse embedded venus_sequence_en.json")
});
static VENUS_ES: Lazy<VenusSequenceData> = Lazy::new(|| {
    serde_json::from_str(VENUS_JSON_ES).expect("Failed to parse embedded venus_sequence_es.json")
});

/// Venus Sequence reference data for the given language code.
pub fn get_venus_sequence(lang: &str) -> &'static VenusSequenceData {
    match lang {
        "en" => &VENUS_EN,
        "es" => &VENUS_ES,
        _ => &VENUS_RU,
    }
}
