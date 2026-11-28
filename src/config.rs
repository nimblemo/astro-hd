#[cfg(feature = "rag")]
use crate::query::QueryScenarioConfig;
use crate::scenario::{builtin_topic, DetailLevel, Scenario, ScenarioSet, BUILTIN_TOPICS};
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

/// Named user-defined topic (rendered as a set of blocks).
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TopicConfig {
    #[serde(default)]
    pub detail: DetailLevel,
    #[serde(default)]
    pub scenarios: Vec<Scenario>,
}

impl TopicConfig {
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
    pub topics: BTreeMap<String, TopicConfig>,
    #[cfg(feature = "rag")]
    #[serde(default)]
    pub rag: RagConfig,
}

/// RAG settings used by the `ask` subcommand (fastembed embeddings + llama.cpp).
/// Compiled only with the `rag` feature.
#[cfg(feature = "rag")]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RagConfig {
    /// Embedding cache folder. Defaults to the platform data directory.
    #[serde(default)]
    pub cache_dir: Option<String>,
    /// Download missing models and llama.cpp binaries on the first `ask` call.
    #[serde(default = "default_rag_auto_pull")]
    pub auto_pull_models: bool,
    /// Number of retrieved fragments.
    #[serde(default = "default_rag_top_k")]
    pub top_k: usize,
    /// Target chunk size in characters.
    #[serde(default = "default_rag_chunk_chars")]
    pub chunk_chars: usize,
    /// Chunk overlap in characters.
    #[serde(default = "default_rag_chunk_overlap")]
    pub chunk_overlap: usize,
    /// Maximum size of the chart JSON attached to the prompt.
    #[serde(default = "default_rag_max_chart_chars")]
    pub max_chart_chars: usize,
    /// Context window passed to llama.cpp as `--ctx-size`.
    #[serde(default = "default_rag_num_ctx")]
    pub num_ctx: usize,
    /// How long the background runtime (and its llama.cpp server) stays alive
    /// after the last CLI call, in seconds. `0` disables the runtime and falls
    /// back to a one-shot server per `ask`.
    #[serde(default = "default_rag_keep_alive_secs")]
    pub keep_alive_secs: u64,
    /// User-defined query scenarios (composed with chart data).
    #[serde(default)]
    pub query_scenarios: BTreeMap<String, QueryScenarioConfig>,
    /// PDF/EPUB/DOCX → Markdown conversion used by `kb add`.
    #[serde(default)]
    pub ocr: OcrConfig,
    /// Device used by llama.cpp: `auto` (GPU when detected), `gpu` or `cpu`.
    #[serde(default = "default_device")]
    pub device: String,
    /// Fastembed model used for retrieval.
    #[serde(default = "default_local_embed_model")]
    pub local_embed_model: String,
}

/// Document conversion settings (Firecrawl `/v2/parse`).
#[cfg(feature = "rag")]
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OcrConfig {
    /// Convert non-text documents on `kb add` instead of rejecting them.
    #[serde(default = "default_ocr_enabled")]
    pub enabled: bool,
    /// Firecrawl parse endpoint.
    #[serde(default = "default_ocr_api_url")]
    pub api_url: String,
    /// Environment variable with the API key.
    #[serde(default = "default_ocr_api_key_env")]
    pub api_key_env: String,
    /// API key stored directly in the config (takes precedence over the env var).
    #[serde(default)]
    pub api_key: Option<String>,
    /// PDF parsing strategy: `auto`, `fast` or `ocr`.
    #[serde(default = "default_ocr_mode")]
    pub mode: String,
    /// Cap the number of parsed pages (useful to control cost).
    #[serde(default)]
    pub max_pages: Option<usize>,
    /// HTTP timeout for one conversion, in seconds.
    #[serde(default = "default_ocr_timeout_secs")]
    pub timeout_secs: u64,
}

#[cfg(feature = "rag")]
impl Default for RagConfig {
    fn default() -> Self {
        Self {
            cache_dir: None,
            auto_pull_models: default_rag_auto_pull(),
            top_k: default_rag_top_k(),
            chunk_chars: default_rag_chunk_chars(),
            chunk_overlap: default_rag_chunk_overlap(),
            max_chart_chars: default_rag_max_chart_chars(),
            num_ctx: default_rag_num_ctx(),
            keep_alive_secs: default_rag_keep_alive_secs(),
            query_scenarios: BTreeMap::new(),
            ocr: OcrConfig::default(),
            device: default_device(),
            local_embed_model: default_local_embed_model(),
        }
    }
}

#[cfg(feature = "rag")]
impl Default for OcrConfig {
    fn default() -> Self {
        Self {
            enabled: default_ocr_enabled(),
            api_url: default_ocr_api_url(),
            api_key_env: default_ocr_api_key_env(),
            api_key: None,
            mode: default_ocr_mode(),
            max_pages: None,
            timeout_secs: default_ocr_timeout_secs(),
        }
    }
}

#[cfg(feature = "rag")]
fn default_rag_auto_pull() -> bool {
    true
}

#[cfg(feature = "rag")]
fn default_rag_top_k() -> usize {
    6
}

#[cfg(feature = "rag")]
fn default_rag_chunk_chars() -> usize {
    1200
}

#[cfg(feature = "rag")]
fn default_rag_chunk_overlap() -> usize {
    150
}

#[cfg(feature = "rag")]
fn default_rag_max_chart_chars() -> usize {
    16000
}

#[cfg(feature = "rag")]
fn default_rag_num_ctx() -> usize {
    16384
}

#[cfg(feature = "rag")]
fn default_rag_keep_alive_secs() -> u64 {
    1800
}

#[cfg(feature = "rag")]
fn default_ocr_enabled() -> bool {
    true
}

#[cfg(feature = "rag")]
fn default_ocr_api_url() -> String {
    "https://api.firecrawl.dev/v2/parse".to_string()
}

#[cfg(feature = "rag")]
fn default_ocr_api_key_env() -> String {
    "FIRECRAWL_API_KEY".to_string()
}

#[cfg(feature = "rag")]
fn default_ocr_mode() -> String {
    "auto".to_string()
}

#[cfg(feature = "rag")]
fn default_ocr_timeout_secs() -> u64 {
    600
}

#[cfg(feature = "rag")]
fn default_device() -> String {
    "auto".to_string()
}

#[cfg(feature = "rag")]
fn default_local_embed_model() -> String {
    "multilingual-e5-small".to_string()
}

fn default_language() -> String {
    "en".to_string()
}

impl Default for Config {
    fn default() -> Self {
        Self {
            language: default_language(),
            output: OutputConfig::default(),
            topics: BTreeMap::new(),
            #[cfg(feature = "rag")]
            rag: RagConfig::default(),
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

    /// Set the device used by llama.cpp (`auto`, `gpu` or `cpu`).
    #[cfg(feature = "rag")]
    pub fn set_device(&mut self, device: &str) -> Result<(), String> {
        match device.to_ascii_lowercase().as_str() {
            "auto" | "gpu" | "cpu" => {
                self.rag.device = device.to_ascii_lowercase();
                self.save()
            }
            _ => Err(format!(
                "Unsupported device: {}. Supported: auto, gpu, cpu",
                device
            )),
        }
    }

    /// Store the Firecrawl API key used for document conversion.
    #[cfg(feature = "rag")]
    pub fn set_ocr_api_key(&mut self, key: &str) -> Result<(), String> {
        let key = key.trim();
        if key.is_empty() {
            return Err("API key must not be empty".to_string());
        }
        self.rag.ocr.api_key = Some(key.to_string());
        self.save()
    }

    /// Apply a topic (user-defined or built-in) as the default output
    pub fn set_topic(&mut self, name: &str) -> Result<(), String> {
        let (detail, set) = self.resolve_topic(name)?;
        self.output.detail = detail;
        self.output.scenarios = set.iter().collect();
        self.save()
    }

    /// Resolve a topic by name. User-defined topics take precedence over built-in ones.
    pub fn resolve_topic(&self, name: &str) -> Result<(DetailLevel, ScenarioSet), String> {
        if let Some(topic) = self.topics.get(name) {
            return Ok(topic.parts());
        }
        builtin_topic(name).ok_or_else(|| {
            format!(
                "Unknown topic: '{}'. Available: {}",
                name,
                self.available_topics().join(", ")
            )
        })
    }

    /// All topic names (user-defined first, then built-in ones).
    pub fn available_topics(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        names.extend(self.topics.keys().cloned());
        for name in BUILTIN_TOPICS {
            if !names.iter().any(|n| n == name) {
                names.push((*name).to_string());
            }
        }
        names
    }

    /// Embedding cache folder for the RAG index.
    #[cfg(feature = "rag")]
    pub fn rag_cache_dir(&self) -> PathBuf {
        if let Some(dir) = &self.rag.cache_dir {
            return PathBuf::from(dir);
        }
        ProjectDirs::from("com", "nimblemo", "astro-hd")
            .map(|dirs| dirs.data_dir().join("rag"))
            .unwrap_or_else(|| PathBuf::from(".astro-hd-rag"))
    }

    fn get_config_path() -> Option<PathBuf> {
        ProjectDirs::from("com", "nimblemo", "astro-hd")
            .map(|proj_dirs| proj_dirs.config_dir().join("config.json"))
    }
}
