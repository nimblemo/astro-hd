/// Query scenarios: named question sets composed with CLI chart data.
///
/// A query scenario decides which chart blocks are attached to the RAG context
/// and provides a default question. The chart itself is always produced by the
/// CLI calculation, so answers are grounded in computed values.
use crate::config::Config;
use crate::scenario::{builtin_topic, DetailLevel, Scenario, ScenarioSet};
use serde::{Deserialize, Serialize};

/// Query scenarios available without configuration.
pub const BUILTIN_QUERY_SCENARIOS: &[&str] = &["reading", "career", "psyche", "genekeys"];

/// User-defined query scenario from `config.json` (`rag.query_scenarios`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QueryScenarioConfig {
    /// Custom system prompt passed to the agent instead of the localized default.
    #[serde(default)]
    pub system_prompt: Option<String>,
    /// Chart blocks attached to the RAG context. Empty means inherit from the built-in scenario.
    #[serde(default)]
    pub scenarios: Vec<Scenario>,
    #[serde(default)]
    pub detail: DetailLevel,
    /// Default question used when none is passed on the command line.
    #[serde(default)]
    pub default_question: Option<String>,
}

/// Resolved query scenario: chart composition + prompt overrides.
#[derive(Debug, Clone)]
pub struct QueryScenarioSpec {
    pub id: String,
    pub detail: DetailLevel,
    pub scenarios: ScenarioSet,
    pub system_prompt: Option<String>,
    pub default_question: Option<String>,
}

impl QueryScenarioSpec {
    /// i18n key of the built-in default question, if this is a built-in scenario.
    pub fn question_key(&self) -> Option<&'static str> {
        builtin_question_key(&self.id)
    }
}

/// Resolve a query scenario by name. User-defined scenarios take precedence.
pub fn resolve_query_scenario(config: &Config, name: &str) -> Option<QueryScenarioSpec> {
    if let Some(custom) = config.rag.query_scenarios.get(name) {
        let (detail, scenarios) = if custom.scenarios.is_empty() {
            builtin_chart(name).unwrap_or((DetailLevel::Detailed, ScenarioSet::all()))
        } else {
            (
                custom.detail,
                ScenarioSet::new(custom.scenarios.iter().copied()),
            )
        };

        return Some(QueryScenarioSpec {
            id: name.to_string(),
            detail,
            scenarios,
            system_prompt: custom.system_prompt.clone(),
            default_question: custom.default_question.clone(),
        });
    }

    let (detail, scenarios) = builtin_chart(name)?;
    Some(QueryScenarioSpec {
        id: name.to_string(),
        detail,
        scenarios,
        system_prompt: None,
        default_question: None,
    })
}

/// All query scenario names (user-defined first, then built-in ones).
pub fn available_query_scenarios(config: &Config) -> Vec<String> {
    let mut names: Vec<String> = config.rag.query_scenarios.keys().cloned().collect();
    for name in BUILTIN_QUERY_SCENARIOS {
        if !names.iter().any(|n| n == name) {
            names.push((*name).to_string());
        }
    }
    names
}

/// Built-in query scenarios reuse the output topics for chart composition.
fn builtin_chart(name: &str) -> Option<(DetailLevel, ScenarioSet)> {
    let chart = match name {
        "reading" => (
            DetailLevel::Compact,
            ScenarioSet::new([
                Scenario::Core,
                Scenario::Centers,
                Scenario::Channels,
                Scenario::Planets,
                Scenario::Relationships,
            ]),
        ),
        "career" => builtin_topic("career")?,
        "psyche" => builtin_topic("psyche")?,
        "genekeys" => builtin_topic("genekeys")?,
        _ => return None,
    };
    Some(chart)
}

fn builtin_question_key(name: &str) -> Option<&'static str> {
    match name {
        "reading" => Some("query.question.reading"),
        "career" => Some("query.question.career"),
        "psyche" => Some("query.question.psyche"),
        "genekeys" => Some("query.question.genekeys"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn career_scenario_uses_career_topic() {
        let config = Config::default();
        let spec = resolve_query_scenario(&config, "career").unwrap();
        let (detail, scenarios) = builtin_topic("career").unwrap();
        assert_eq!(spec.detail, detail);
        assert_eq!(spec.scenarios.ids(), scenarios.ids());
    }

    #[test]
    fn unknown_scenario_is_none() {
        let config = Config::default();
        assert!(resolve_query_scenario(&config, "missing").is_none());
    }

    #[test]
    fn custom_scenario_overrides_builtin() {
        let mut config = Config::default();
        config.rag.query_scenarios.insert(
            "career".into(),
            QueryScenarioConfig {
                default_question: Some("Custom question".into()),
                scenarios: vec![Scenario::Core, Scenario::Centers],
                ..Default::default()
            },
        );

        let spec = resolve_query_scenario(&config, "career").unwrap();
        assert_eq!(spec.scenarios.ids(), vec!["core", "centers"]);
        assert_eq!(spec.default_question.as_deref(), Some("Custom question"));
    }

    #[test]
    fn custom_scenario_without_chart_inherits_builtin() {
        let mut config = Config::default();
        config
            .rag
            .query_scenarios
            .insert("genekeys".into(), QueryScenarioConfig::default());

        let spec = resolve_query_scenario(&config, "genekeys").unwrap();
        let (_, expected) = builtin_topic("genekeys").unwrap();
        assert_eq!(spec.scenarios.ids(), expected.ids());
    }
}
