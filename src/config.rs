use crate::scenario::{builtin_preset, DetailLevel, Scenario, ScenarioSet, BUILTIN_PRESETS};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

/// Default output configuration (which scenarios are rendered).
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OutputConfig {
    #[serde(default)]
    pub detail: DetailLevel,
    /// Empty list means "all scenarios".
    #[serde(default)]
    pub scenarios: Vec<Scenario>,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            detail: DetailLevel::Detailed,
            scenarios: Vec::new(),
        }
    }
}

impl OutputConfig {
    pub fn scenario_set(&self) -> ScenarioSet {
        if self.scenarios.is_empty() {
            ScenarioSet::all()
        } else {
            ScenarioSet::new(self.scenarios.iter().copied())
        }
    }
}

/// Named user-defined preset.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct PresetConfig {
    #[serde(default)]
    pub detail: DetailLevel,
    #[serde(default)]
    pub scenarios: Vec<Scenario>,
}

impl PresetConfig {
    fn parts(&self) -> (DetailLevel, ScenarioSet) {
        let set = if self.scenarios.is_empty() {
            ScenarioSet::all()
        } else {
            ScenarioSet::new(self.scenarios.iter().copied())
        };
        (self.detail, set)
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Config {
    #[serde(default = "default_language")]
    pub language: String,
    #[serde(default)]
    pub output: OutputConfig,
    #[serde(default)]
    pub presets: BTreeMap<String, PresetConfig>,
}

fn default_language() -> String {
    "ru".to_string()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: default_language(),
            output: OutputConfig::default(),
            presets: BTreeMap::new(),
        }
    }
}

impl Config {
    /// Load configuration from file or return default
    pub fn load() -> Self {
        let config_path = Self::get_config_path();
        if let Some(path) = config_path {
            if path.exists() {
                if let Ok(content) = fs::read_to_string(path) {
                    if let Ok(config) = serde_json::from_str(&content) {
                        return config;
                    }
                }
            }
        }
        Self::default()
    }

    /// Save configuration to file
    pub fn save(&self) -> Result<(), String> {
        let config_path = Self::get_config_path().ok_or("Could not determine config path")?;

        // Ensure directory exists
        if let Some(parent) = config_path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }

        let content = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(config_path, content).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Set default language
    pub fn set_language(&mut self, lang: &str) -> Result<(), String> {
        match lang {
            "en" | "ru" | "es" => {
                self.language = lang.to_string();
                self.save()
            }
            _ => Err(format!(
                "Unsupported language: {}. Supported: en, ru, es",
                lang
            )),
        }
    }

    /// Set default display scenarios
    pub fn set_scenarios(&mut self, scenarios: Vec<Scenario>) -> Result<(), String> {
        if scenarios.is_empty() {
            return Err("At least one scenario must be specified".to_string());
        }
        self.output.scenarios = ScenarioSet::new(scenarios).iter().collect();
        self.save()
    }

    /// Set default detail level
    pub fn set_detail(&mut self, detail: DetailLevel) -> Result<(), String> {
        self.output.detail = detail;
        self.save()
    }

    /// Apply a preset (user-defined or built-in) as the default output
    pub fn set_preset(&mut self, name: &str) -> Result<(), String> {
        let (detail, set) = self.resolve_preset(name)?;
        self.output.detail = detail;
        self.output.scenarios = set.iter().collect();
        self.save()
    }

    /// Resolve a preset by name. User-defined presets take precedence over built-in ones.
    pub fn resolve_preset(&self, name: &str) -> Result<(DetailLevel, ScenarioSet), String> {
        if let Some(preset) = self.presets.get(name) {
            return Ok(preset.parts());
        }
        builtin_preset(name).ok_or_else(|| {
            format!(
                "Unknown preset: '{}'. Available: {}",
                name,
                self.available_presets().join(", ")
            )
        })
    }

    /// All preset names (user-defined first, then built-in ones).
    pub fn available_presets(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        names.extend(self.presets.keys().cloned());
        for name in BUILTIN_PRESETS {
            if !names.iter().any(|n| n == name) {
                names.push((*name).to_string());
            }
        }
        names
    }

    fn get_config_path() -> Option<PathBuf> {
        ProjectDirs::from("com", "nimblemo", "astro-hd")
            .map(|proj_dirs| proj_dirs.config_dir().join("config.json"))
    }
}
