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
    /// What this planet means inside an activation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planet_meaning: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ChannelInfo {
    pub key: String,
    pub name: String,
    /// Center on the first end of the channel.
    pub center_a: String,
    /// Center on the second end of the channel.
    pub center_b: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub circuit: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sub_circuit: Option<String>,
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
    /// Center key, e.g. "sacral".
    pub key: String,
    pub defined: bool,
    /// What the center is responsible for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// How the center works when defined.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub defined_meaning: Option<String>,
    /// How the center works when open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open_meaning: Option<String>,
    /// Not-self theme of the open center.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_self: Option<String>,
    /// Biological correlation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub biology: Option<String>,
    /// Pressure / awareness / motor / expression.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub center_type: Option<String>,
    /// Active gates that belong to this center.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gates: Vec<u8>,
    /// Active channels attached to this center.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channels: Vec<String>,
    /// Zero-based index of the definition area this center belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub definition_group: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behavior_normal: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub behavior_distorted: Option<String>,
}

/// One connected area of defined centers (a definition group).
#[derive(Debug, Clone, Serialize)]
pub struct DefinitionGroup {
    /// Zero-based group index.
    pub index: usize,
    pub centers: Vec<String>,
    pub gates: Vec<u8>,
    pub channels: Vec<String>,
}

/// A hanging gate and the channel it could complete with another person's activation.
#[derive(Debug, Clone, Serialize)]
pub struct HangingGateInfo {
    pub gate: u8,
    pub gate_name: String,
    pub center: String,
    /// The gate that is missing to complete the channel.
    pub partner_gate: u8,
    pub partner_center: String,
    pub channel: String,
    pub channel_name: String,
    /// For bridges: the two definition groups the channel would connect.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connects_groups: Option<(usize, usize)>,
}

/// Split definition, its groups and the gaps between them.
#[derive(Debug, Clone, Serialize)]
pub struct DefinitionInfo {
    /// none, single, split, triple_split or quadruple_split.
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub groups: Vec<DefinitionGroup>,
    /// Hanging gates that would connect two different groups.
    pub bridges: Vec<HangingGateInfo>,
    /// Other hanging gates (potential electromagnetic channels with an open center).
    pub hanging_gates: Vec<HangingGateInfo>,
}

/// One line of the profile: conscious (personality) or unconscious (design).
#[derive(Debug, Clone, Serialize)]
pub struct ProfileLineInfo {
    /// "personality" or "design".
    pub side: String,
    pub line: u8,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub not_self: Option<String>,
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_signature: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_not_self: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_aura: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub type_population: Option<String>,
    pub profile: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_lines: Option<Vec<ProfileLineInfo>>,
    pub authority: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authority_description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authority_timeframe: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authority_questions: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub authority_avoid: Option<String>,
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
    pub definition: Option<DefinitionInfo>,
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
