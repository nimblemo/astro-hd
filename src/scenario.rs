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
    Definition,
    Incarnation,
    Centers,
    Channels,
    Planets,
    Circuits,
    Variables,
    Relationships,
    Business,
    #[value(name = "genekeys")]
    #[serde(rename = "genekeys")]
    GeneKeys,
    Venus,
}

impl Scenario {
    /// Canonical render order (matches the original output layout).
    pub const ALL: [Scenario; 12] = [
        Scenario::Core,
        Scenario::Definition,
        Scenario::Incarnation,
        Scenario::Business,
        Scenario::Channels,
        Scenario::Planets,
        Scenario::GeneKeys,
        Scenario::Venus,
        Scenario::Centers,
        Scenario::Relationships,
        Scenario::Variables,
        Scenario::Circuits,
    ];

    pub fn id(&self) -> &'static str {
        match self {
            Scenario::Core => "core",
            Scenario::Definition => "definition",
            Scenario::Incarnation => "incarnation",
            Scenario::Centers => "centers",
            Scenario::Channels => "channels",
            Scenario::Planets => "planets",
            Scenario::Circuits => "circuits",
            Scenario::Variables => "variables",
            Scenario::Relationships => "relationships",
            Scenario::Business => "business",
            Scenario::GeneKeys => "genekeys",
            Scenario::Venus => "venus",
        }
    }

    pub fn title_key(&self) -> &'static str {
        match self {
            Scenario::Core => "scenario.core",
            Scenario::Definition => "scenario.definition",
            Scenario::Incarnation => "scenario.incarnation",
            Scenario::Centers => "scenario.centers",
            Scenario::Channels => "scenario.channels",
            Scenario::Planets => "scenario.planets",
            Scenario::Circuits => "scenario.circuits",
            Scenario::Variables => "scenario.variables",
            Scenario::Relationships => "scenario.relationships",
            Scenario::Business => "scenario.business",
            Scenario::GeneKeys => "scenario.genekeys",
            Scenario::Venus => "scenario.venus",
        }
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
    pub definition: bool,
    pub definition_descriptions: bool,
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
            definition: true,
            definition_descriptions: true,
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

    /// The parts that the SVG drawing shows: the core properties, the
    /// definition, the incarnation cross and the variable arrows.
    pub fn for_svg() -> Self {
        Self {
            core_descriptions: true,
            definition: true,
            definition_descriptions: false,
            incarnation: true,
            incarnation_descriptions: false,
            channel_descriptions: false,
            gate_descriptions: false,
            gene_keys: false,
            gene_key_descriptions: false,
            venus: false,
            venus_descriptions: false,
            center_behavior: false,
            business: false,
            fear: false,
            sexuality: false,
            love: false,
            variables: false,
            circuit_scores: false,
        }
    }

    pub fn for_output(scenarios: &ScenarioSet, detail: DetailLevel) -> Self {
        let detailed = detail == DetailLevel::Detailed;
        Self {
            core_descriptions: detailed && scenarios.contains(Scenario::Core),
            definition: scenarios.contains(Scenario::Definition),
            definition_descriptions: detailed && scenarios.contains(Scenario::Definition),
            incarnation: scenarios.contains(Scenario::Incarnation),
            incarnation_descriptions: detailed && scenarios.contains(Scenario::Incarnation),
            channel_descriptions: detailed && scenarios.contains(Scenario::Channels),
            gate_descriptions: detailed && scenarios.contains(Scenario::Planets),
            gene_keys: scenarios.contains(Scenario::GeneKeys),
            gene_key_descriptions: detailed && scenarios.contains(Scenario::GeneKeys),
            venus: scenarios.contains(Scenario::Venus),
            venus_descriptions: detailed && scenarios.contains(Scenario::Venus),
            center_behavior: detailed && scenarios.contains(Scenario::Centers),
            business: scenarios.contains(Scenario::Business),
            fear: scenarios.contains(Scenario::Relationships),
            sexuality: scenarios.contains(Scenario::Relationships),
            love: scenarios.contains(Scenario::Relationships),
            variables: scenarios.contains(Scenario::Variables),
            circuit_scores: scenarios.contains(Scenario::Circuits),
        }
    }
}

/// Built-in topic names (thematic output groups).
pub const BUILTIN_TOPICS: &[&str] = &[
    "full",
    "core",
    "career",
    "psyche",
    "genekeys",
    "venus",
    "variables",
];

/// i18n key with a short description of a built-in topic.
pub fn builtin_topic_description_key(name: &str) -> Option<&'static str> {
    match name {
        "full" => Some("topic.full"),
        "core" => Some("topic.core"),
        "career" => Some("topic.career"),
        "psyche" => Some("topic.psyche"),
        "genekeys" => Some("topic.genekeys"),
        "venus" => Some("topic.venus"),
        "variables" => Some("topic.variables"),
        _ => None,
    }
}

/// Resolve a built-in topic into a detail level and a scenario set.
pub fn builtin_topic(name: &str) -> Option<(DetailLevel, ScenarioSet)> {
    let topic = match name {
        "full" => (DetailLevel::Detailed, ScenarioSet::all()),
        "core" => (
            DetailLevel::Detailed,
            ScenarioSet::new([
                Scenario::Core,
                Scenario::Definition,
                Scenario::Centers,
                Scenario::Channels,
                Scenario::Planets,
                Scenario::Circuits,
            ]),
        ),
        "career" => (
            DetailLevel::Detailed,
            ScenarioSet::new([
                Scenario::Core,
                Scenario::Definition,
                Scenario::Centers,
                Scenario::Channels,
                Scenario::Planets,
                Scenario::Circuits,
                Scenario::Business,
            ]),
        ),
        "psyche" => (
            DetailLevel::Detailed,
            ScenarioSet::new([
                Scenario::Core,
                Scenario::Definition,
                Scenario::Centers,
                Scenario::Relationships,
            ]),
        ),
        "genekeys" => (
            DetailLevel::Detailed,
            ScenarioSet::new([
                Scenario::Core,
                Scenario::Definition,
                Scenario::Planets,
                Scenario::GeneKeys,
                Scenario::Channels,
                Scenario::Circuits,
            ]),
        ),
        "venus" => (
            DetailLevel::Detailed,
            ScenarioSet::new([
                Scenario::Core,
                Scenario::Definition,
                Scenario::Planets,
                Scenario::GeneKeys,
                Scenario::Channels,
                Scenario::Circuits,
                Scenario::Venus,
            ]),
        ),
        "variables" => (
            DetailLevel::Detailed,
            ScenarioSet::new([Scenario::Core, Scenario::Definition, Scenario::Variables]),
        ),
        _ => return None,
    };
    Some(topic)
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
    fn genekeys_topic_has_no_venus_and_venus_topic_extends_it() {
        let (detail, set) = builtin_topic("genekeys").unwrap();
        assert_eq!(detail, DetailLevel::Detailed);
        assert_eq!(
            set.ids(),
            vec![
                "core",
                "definition",
                "channels",
                "planets",
                "genekeys",
                "circuits"
            ]
        );
        let needs = ContentNeeds::for_output(&set, detail);
        assert!(needs.gene_keys);
        assert!(!needs.venus);

        let (detail, set) = builtin_topic("venus").unwrap();
        assert_eq!(detail, DetailLevel::Detailed);
        assert_eq!(
            set.ids(),
            vec![
                "core",
                "definition",
                "channels",
                "planets",
                "genekeys",
                "venus",
                "circuits"
            ]
        );
        let needs = ContentNeeds::for_output(&set, detail);
        assert!(needs.gene_keys);
        assert!(needs.venus);
    }

    #[test]
    fn variables_topic_includes_core_and_variables() {
        let (detail, set) = builtin_topic("variables").unwrap();
        assert_eq!(detail, DetailLevel::Detailed);
        assert_eq!(set.ids(), vec!["core", "definition", "variables"]);
    }

    #[test]
    fn psyche_topic_merges_relationships() {
        let (detail, set) = builtin_topic("psyche").unwrap();
        assert_eq!(detail, DetailLevel::Detailed);
        assert!(set.contains(Scenario::Relationships));
        let needs = ContentNeeds::for_output(&set, detail);
        assert!(needs.fear);
        assert!(needs.sexuality);
        assert!(needs.love);
    }

    #[test]
    fn needs_follow_scenarios_and_detail() {
        let set = ScenarioSet::new([Scenario::Core, Scenario::Relationships]);
        let needs = ContentNeeds::for_output(&set, DetailLevel::Compact);
        assert!(!needs.core_descriptions);
        assert!(needs.fear);
        assert!(!needs.circuit_scores);
    }

    #[test]
    fn incarnation_is_its_own_scenario() {
        let core_only = ScenarioSet::new([Scenario::Core]);
        let needs = ContentNeeds::for_output(&core_only, DetailLevel::Detailed);
        assert!(!needs.incarnation);

        let with_cross = ScenarioSet::new([Scenario::Core, Scenario::Incarnation]);
        let needs = ContentNeeds::for_output(&with_cross, DetailLevel::Detailed);
        assert!(needs.incarnation);
        assert!(needs.incarnation_descriptions);
    }
}
