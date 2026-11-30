use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct CircuitScoreItem {
    pub circuit: String,
    pub circuit_name: String,
    pub circuit_description: String,
    pub sub_circuit: String,
    pub sub_circuit_name: String,
    pub score: f64,
    pub planet_count: usize,
    pub channel_count: usize,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlanetPosition {
    pub planet: String,
    pub index: usize,
    pub longitude: f64,
    pub degree: f64, // 0..360
    pub zodiac_sign: String,
    pub zodiac_symbol: String, // e.g. "♉"
    pub planet_symbol: String, // e.g. "☉"
    pub zodiac_degree: f64,    // 0..30
    pub gate: u8,
    pub line: u8,
    pub color: u8,
    pub tone: u8,
    pub base: u8,
    pub gate_name: Option<String>,
    pub gate_description: Option<String>,
    pub line_description: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelInfo {
    pub key: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// One sphere of the Venus Sequence: a planet position plus the book's line text.
#[derive(Debug, Clone, Serialize)]
pub struct VenusSphere {
    /// Stable sphere id: purpose, attraction, iq, eq, sq, core.
    pub key: String,
    pub name: String,
    pub planet: String,
    pub planet_symbol: String,
    /// "personality" or "design"
    pub side: String,
    pub gate: u8,
    pub line: u8,
    /// Gate and line as the book writes it, e.g. "48.6".
    pub key_line: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gate_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gift: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub siddhi: Option<String>,
    pub line_name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_shadow: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_gift: Option<String>,
    pub line_description: String,
    pub question: String,
    pub moment: String,
    pub description: String,
}

/// Gene Key attached to a Venus step (constant passages use one or two gates).
#[derive(Debug, Clone, Serialize)]
pub struct VenusKey {
    pub gate: u8,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gift: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub siddhi: Option<String>,
}

/// One of the thirteen Venus steps (11–23).
#[derive(Debug, Clone, Serialize)]
pub struct VenusStep {
    pub n: u8,
    /// "sphere" or the passage kind: introduction, dharma, karma, mind, love,
    /// realization, integration.
    pub kind: String,
    pub title: String,
    pub gates: Vec<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sphere: Option<String>,
    pub keys: Vec<VenusKey>,
    pub description: String,
}

/// Practice notes for working with the sequence.
#[derive(Debug, Clone, Serialize)]
pub struct VenusPractice {
    pub phases: String,
    pub phases_description: String,
    pub description: String,
}

/// The complete Venus Sequence map: six spheres and thirteen steps.
#[derive(Debug, Clone, Serialize)]
pub struct VenusSequence {
    pub spheres: Vec<VenusSphere>,
    pub steps: Vec<VenusStep>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub practice: Option<VenusPractice>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CenterInfo {
    pub name: String,
    pub defined: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behavior_normal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behavior_distorted: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HdChart {
    pub birth_date: String,
    pub birth_time: String,
    pub utc_offset: f64,

    #[serde(rename = "type")]
    pub hd_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_description: Option<String>,
    pub profile: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_description: Option<String>,
    pub authority: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authority_description: Option<String>,
    pub strategy: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub strategy_description: Option<String>,
    pub incarnation_cross: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cross_description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub incarnation_gates: Option<Vec<IncarnationGateInfo>>,
    pub personality: Vec<PlanetPosition>,
    pub design: Vec<PlanetPosition>,
    pub channels: Vec<ChannelInfo>,
    pub centers: Vec<CenterInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub business: Option<Vec<InfoItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motivation: Option<Vec<InfoItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment: Option<Vec<InfoItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diet: Option<Vec<InfoItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fear: Option<Vec<InfoItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sexuality: Option<Vec<InfoItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub love: Option<Vec<InfoItem>>,
    /// Perspective / Vision
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vision: Option<Vec<InfoItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gene_keys: Option<Vec<GeneKeyInfo>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit_scores: Option<Vec<CircuitScoreItem>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub venus: Option<VenusSequence>,
}
#[derive(Debug, Clone, Serialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PlanetShortInfo {
    pub name: String,
    pub symbol: String,
}

/// Gene Keys aspect (Shadow, Gift or Siddhi)
#[derive(Debug, Clone, Serialize)]
pub struct GeneKeyAspect {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Gene Keys shadow with its suppressed and reactive expressions
#[derive(Debug, Clone, Serialize)]
pub struct GeneKeyShadow {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suppressed: Option<GeneKeyAspect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reactive: Option<GeneKeyAspect>,
}

/// One of the four gates forming the incarnation cross
#[derive(Debug, Clone, Serialize)]
pub struct IncarnationGateInfo {
    /// "personality" or "design"
    pub side: String,
    pub planet: String,
    pub planet_symbol: String,
    pub gate: u8,
    pub line: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gate_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gate_description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gene_key: Option<GeneKeyInfo>,
}

/// Gene Keys data for an active gate
#[derive(Debug, Clone, Serialize)]
pub struct GeneKeyInfo {
    pub gate: u8,
    pub key: u8,
    pub name: String,
    /// Most significant planet activating the gate.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planet: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planet_symbol: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partner: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shadow: Option<GeneKeyShadow>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gift: Option<GeneKeyAspect>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub siddhi: Option<GeneKeyAspect>,
}

#[derive(Debug, Clone, Serialize)]
pub struct InfoItem {
    pub label: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planets: Option<std::collections::HashSet<PlanetShortInfo>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gate_id: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gate_name: Option<String>,
}
