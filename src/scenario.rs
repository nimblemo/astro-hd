/// Display scenarios: named blocks of the chart output.
///
/// A scenario describes *what* is shown, while `DetailLevel` controls
/// *how much* text is shown inside a block. Scenario sets keep the
/// canonical output order regardless of the order given by the user.
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

/// Single display block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scenario {
    Core,
    Incarnation,
    Business,
    Channels,
    Planets,
    Gates,
    #[value(name = "genekeys", alias = "gene-keys")]
    #[serde(rename = "genekeys")]
    GeneKeys,
    Venus,
    Centers,
    Fear,
    Sexuality,
    Love,
    Variables,
    Circuits,
}

impl Scenario {
    /// Canonical render order (matches the original output layout).
    pub const ALL: [Scenario; 14] = [
        Scenario::Core,
        Scenario::Incarnation,
        Scenario::Business,
        Scenario::Channels,
        Scenario::Planets,
        Scenario::Gates,
        Scenario::GeneKeys,
        Scenario::Venus,
        Scenario::Centers,
        Scenario::Fear,
        Scenario::Sexuality,
        Scenario::Love,
        Scenario::Variables,
        Scenario::Circuits,
    ];

    pub fn id(&self) -> &'static str {
        match self {
            Scenario::Core => "core",
            Scenario::Incarnation => "incarnation",
            Scenario::Business => "business",
            Scenario::Channels => "channels",
            Scenario::Planets => "planets",
            Scenario::Gates => "gates",
            Scenario::GeneKeys => "genekeys",
            Scenario::Venus => "venus",
            Scenario::Centers => "centers",
            Scenario::Fear => "fear",
            Scenario::Sexuality => "sexuality",
            Scenario::Love => "love",
            Scenario::Variables => "variables",
            Scenario::Circuits => "circuits",
        }
    }

    pub fn title_key(&self) -> &'static str {
        match self {
            Scenario::Core => "scenario.core",
            Scenario::Incarnation => "scenario.incarnation",
            Scenario::Business => "scenario.business",
            Scenario::Channels => "scenario.channels",
            Scenario::Planets => "scenario.planets",
            Scenario::Gates => "scenario.gates",
            Scenario::GeneKeys => "scenario.genekeys",
            Scenario::Venus => "scenario.venus",
            Scenario::Centers => "scenario.centers",
            Scenario::Fear => "scenario.fear",
            Scenario::Sexuality => "scenario.sexuality",
            Scenario::Love => "scenario.love",
            Scenario::Variables => "scenario.variables",
            Scenario::Circuits => "scenario.circuits",
        }
    }

    /// Scenarios that have a meaningful compact form.
    /// `gates` consists of text descriptions only, so it is skipped in compact mode.
    pub fn supports_compact(&self) -> bool {
        !matches!(self, Scenario::Gates)
    }

    pub fn order(&self) -> usize {
        Scenario::ALL
            .iter()
            .position(|s| s == self)
            .unwrap_or(usize::MAX)
    }
}

/// Amount of text inside a scenario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DetailLevel {
    /// Values, names and statuses only.
    Compact,
    /// With full descriptions.
    #[default]
    Detailed,
}

impl std::fmt::Display for DetailLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DetailLevel::Compact => write!(f, "compact"),
            DetailLevel::Detailed => write!(f, "detailed"),
        }
    }
}

/// Ordered, de-duplicated set of scenarios.
#[derive(Debug, Clone, Default)]
pub struct ScenarioSet(Vec<Scenario>);

impl ScenarioSet {
    pub fn new<I: IntoIterator<Item = Scenario>>(items: I) -> Self {
        let mut list: Vec<Scenario> = items.into_iter().collect();
        list.sort_by_key(|s| s.order());
        list.dedup();
        Self(list)
    }

    pub fn all() -> Self {
        Self(Scenario::ALL.to_vec())
    }

    pub fn contains(&self, scenario: Scenario) -> bool {
        self.0.contains(&scenario)
    }

    pub fn iter(&self) -> impl Iterator<Item = Scenario> + '_ {
        self.0.iter().copied()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn ids(&self) -> Vec<&'static str> {
        self.iter().map(|s| s.id()).collect()
    }
}

/// Rendering configuration resolved from CLI and config file.
#[derive(Debug, Clone)]
pub struct RenderOptions {
    pub scenarios: ScenarioSet,
    pub detail: DetailLevel,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            scenarios: ScenarioSet::all(),
            detail: DetailLevel::Detailed,
        }
    }
}

/// Which parts of the chart actually have to be calculated.
#[derive(Debug, Clone, Copy)]
pub struct ContentNeeds {
    pub core_descriptions: bool,
    pub incarnation: bool,
    pub incarnation_descriptions: bool,
    pub channel_descriptions: bool,
    pub gate_descriptions: bool,
    pub gene_keys: bool,
    pub gene_key_descriptions: bool,
    pub venus: bool,
    pub venus_descriptions: bool,
    pub center_behavior: bool,
    pub business: bool,
    pub fear: bool,
    pub sexuality: bool,
    pub love: bool,
    pub variables: bool,
    pub circuit_scores: bool,
}

impl ContentNeeds {
    /// Everything (used for JSON/YAML output, which is not affected by scenarios).
    pub fn full() -> Self {
        Self {
            core_descriptions: true,
            incarnation: true,
            incarnation_descriptions: true,
            channel_descriptions: true,
            gate_descriptions: true,
            gene_keys: true,
            gene_key_descriptions: true,
            venus: true,
            venus_descriptions: true,
            center_behavior: true,
            business: true,
            fear: true,
            sexuality: true,
            love: true,
            variables: true,
            circuit_scores: true,
        }
    }

    pub fn for_output(scenarios: &ScenarioSet, detail: DetailLevel) -> Self {
        let detailed = detail == DetailLevel::Detailed;
        Self {
            core_descriptions: detailed && scenarios.contains(Scenario::Core),
            incarnation: scenarios.contains(Scenario::Incarnation),
            incarnation_descriptions: detailed && scenarios.contains(Scenario::Incarnation),
            channel_descriptions: detailed && scenarios.contains(Scenario::Channels),
            gate_descriptions: detailed && scenarios.contains(Scenario::Gates),
            gene_keys: scenarios.contains(Scenario::GeneKeys),
            gene_key_descriptions: detailed && scenarios.contains(Scenario::GeneKeys),
            venus: scenarios.contains(Scenario::Venus),
            venus_descriptions: detailed && scenarios.contains(Scenario::Venus),
            center_behavior: detailed && scenarios.contains(Scenario::Centers),
            business: scenarios.contains(Scenario::Business),
            fear: scenarios.contains(Scenario::Fear),
            sexuality: scenarios.contains(Scenario::Sexuality),
            love: scenarios.contains(Scenario::Love),
            variables: scenarios.contains(Scenario::Variables),
            circuit_scores: scenarios.contains(Scenario::Circuits),
        }
    }
}

/// Built-in preset names.
pub const BUILTIN_PRESETS: &[&str] = &[
    "full",
    "short",
    "summary",
    "business",
    "relationships",
    "variables",
    "genekeys",
    "venus",
];

/// i18n key with a short description of a built-in preset.
pub fn builtin_preset_description_key(name: &str) -> Option<&'static str> {
    match name {
        "full" => Some("preset.full"),
        "short" => Some("preset.short"),
        "summary" => Some("preset.summary"),
        "business" => Some("preset.business"),
        "relationships" => Some("preset.relationships"),
        "variables" => Some("preset.variables"),
        "genekeys" => Some("preset.genekeys"),
        "venus" => Some("preset.venus"),
        _ => None,
    }
}

/// Resolve a built-in preset into a detail level and a scenario set.
pub fn builtin_preset(name: &str) -> Option<(DetailLevel, ScenarioSet)> {
    let preset = match name {
        "full" => (DetailLevel::Detailed, ScenarioSet::all()),
        "short" => (
            DetailLevel::Compact,
            ScenarioSet::new([
                Scenario::Core,
                Scenario::Channels,
                Scenario::Planets,
                Scenario::Centers,
                Scenario::Fear,
                Scenario::Sexuality,
                Scenario::Love,
            ]),
        ),
        "summary" => (DetailLevel::Compact, ScenarioSet::new([Scenario::Core])),
        "business" => (
            DetailLevel::Detailed,
            ScenarioSet::new([
                Scenario::Core,
                Scenario::Channels,
                Scenario::Planets,
                Scenario::Business,
                Scenario::Circuits,
            ]),
        ),
        "relationships" => (
            DetailLevel::Detailed,
            ScenarioSet::new([
                Scenario::Core,
                Scenario::Centers,
                Scenario::Fear,
                Scenario::Sexuality,
                Scenario::Love,
            ]),
        ),
        "variables" => (
            DetailLevel::Detailed,
            ScenarioSet::new([Scenario::Core, Scenario::Variables]),
        ),
        "genekeys" => (
            DetailLevel::Detailed,
            ScenarioSet::new([Scenario::Core, Scenario::Planets, Scenario::GeneKeys]),
        ),
        "venus" => (
            DetailLevel::Detailed,
            ScenarioSet::new([Scenario::Core, Scenario::Venus]),
        ),
        _ => return None,
    };
    Some(preset)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenario_set_keeps_canonical_order_and_dedups() {
        let set = ScenarioSet::new([
            Scenario::Centers,
            Scenario::Core,
            Scenario::Centers,
            Scenario::Channels,
        ]);
        assert_eq!(set.ids(), vec!["core", "channels", "centers"]);
    }

    #[test]
    fn short_preset_keeps_text_sections() {
        let (detail, set) = builtin_preset("short").unwrap();
        assert_eq!(detail, DetailLevel::Compact);
        assert!(set.contains(Scenario::Fear));
        assert!(!set.contains(Scenario::Business));
    }

    #[test]
    fn genekeys_preset_includes_descriptions() {
        let (detail, set) = builtin_preset("genekeys").unwrap();
        assert_eq!(detail, DetailLevel::Detailed);
        assert!(set.contains(Scenario::GeneKeys));
        let needs = ContentNeeds::for_output(&set, detail);
        assert!(needs.gene_keys);
        assert!(needs.gene_key_descriptions);
    }

    #[test]
    fn venus_preset_includes_core_and_venus() {
        let (detail, set) = builtin_preset("venus").unwrap();
        assert_eq!(detail, DetailLevel::Detailed);
        assert_eq!(set.ids(), vec!["core", "venus"]);
    }

    #[test]
    fn needs_follow_scenarios_and_detail() {
        let (detail, set) = builtin_preset("short").unwrap();
        let needs = ContentNeeds::for_output(&set, detail);
        assert!(!needs.core_descriptions);
        assert!(needs.fear);
        assert!(!needs.circuit_scores);
    }
}
