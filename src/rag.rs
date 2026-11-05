/// RAG integration on top of the Rig framework.
///
/// Retrieval uses in-process fastembed embeddings and generation runs on a
/// supervised llama.cpp server (`crate::llama`), which the CLI downloads and
/// starts on demand.
///
/// Composition model:
/// 1. the knowledge base is chunked and embedded once (cached on disk);
/// 2. a query retrieves the top-k fragments from `InMemoryVectorStore`;
/// 3. the fragments and the CLI-generated chart JSON are passed to a Rig agent
///    as static context, so the answer is grounded in both.
use crate::calc;
use crate::config::{Config, RagConfig};
use crate::query::resolve_query_scenario;
use crate::scenario::{ContentNeeds, DetailLevel, RenderOptions};
use anyhow::{Context, Result};
use rig::embeddings::Embedding;
use rig::prelude::*;
use rig::providers::openai;
use rig::vector_store::in_memory_store::{InMemoryVectorIndex, InMemoryVectorStore};
use rig::vector_store::VectorSearchRequest;
use rig::AgentBuilder;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

const CACHE_VERSION: u32 = 2;

/// Parsed birth data for the chart calculation.
pub struct BirthInput {
    pub year: i32,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub utc_offset: f64,
}

/// Everything needed for one `ask` call.
pub struct AskOptions {
    pub birth: BirthInput,
    pub question: Option<String>,
    pub query_scenario: String,
    /// Explicit CLI selection (`--scenarios` / `--topic` / `--detail`) wins over the query scenario.
    pub chart: Option<RenderOptions>,
    pub top_k: Option<usize>,
    pub lang: String,
}

/// Retrieved knowledge fragment.
#[derive(Debug, Clone, Serialize)]
pub struct SourceRef {
    pub source: String,
    pub score: f64,
}

/// Retrieval-only result (no generation).
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub source: String,
    pub score: f64,
    pub text: String,
}

/// Rendered answer plus retrieval metadata.
pub struct AskAnswer {
    pub scenario: String,
    pub question: String,
    pub answer: String,
    pub sources: Vec<SourceRef>,
}

/// Result of an index build/reuse.
#[derive(Debug, Clone, Copy)]
pub struct IndexReport {
    pub files: usize,
    pub chunks: usize,
    pub reused: bool,
}

/// Document chunk stored in the vector store.
#[derive(Debug, Clone, Eq, PartialEq, Serialize, Deserialize)]
struct ChunkDoc {
    id: String,
    source: String,
    text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedChunk {
    id: String,
    text: String,
    embedding: Vec<f64>,
}

/// Embeddings of one registered document.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct CachedFile {
    size: u64,
    modified: u64,
    chunks: Vec<CachedChunk>,
}

#[derive(Debug, Serialize, Deserialize)]
struct IndexCache {
    version: u32,
    model: String,
    chunk_chars: usize,
    chunk_overlap: usize,
    /// Keyed by the absolute path of the registered document.
    #[serde(default)]
    files: BTreeMap<String, CachedFile>,
}

impl IndexCache {
    fn new(rag: &RagConfig) -> Self {
        Self {
            version: CACHE_VERSION,
            model: embed_model_id(rag).to_string(),
            chunk_chars: rag.chunk_chars,
            chunk_overlap: rag.chunk_overlap,
            files: BTreeMap::new(),
        }
    }

    fn matches(&self, rag: &RagConfig) -> bool {
        self.version == CACHE_VERSION
            && self.model == embed_model_id(rag)
            && self.chunk_chars == rag.chunk_chars
            && self.chunk_overlap == rag.chunk_overlap
    }
}

/// Fail early (before downloading models) when the registry is empty.
fn ensure_documents(config: &Config) -> Result<()> {
    let documents = crate::library::documents(config).map_err(anyhow::Error::msg)?;
    if documents.is_empty() {
        return Err(anyhow::anyhow!(
            "No documents registered. Add files with `astro-hd kb add <path>`."
        ));
    }
    Ok(())
}

/// Identifier of the embedding model; it also keys the on-disk index cache.
fn embed_model_id(rag: &RagConfig) -> &str {
    &rag.local_embed_model
}

/// Load the in-process fastembed model used for retrieval.
async fn embedding_model(config: &Config) -> Result<rig_fastembed::EmbeddingModel> {
    eprintln!(
        "Loading embedding model '{}'...",
        config.rag.local_embed_model
    );
    crate::local::embedding_model(
        config.rag.local_embed_model.clone(),
        crate::local::embedding_cache_dir(config),
    )
    .await
}

/// Index the registered documents (incremental, embeddings cached on disk).
///
/// With `force`, the existing cache is ignored and every chunk is embedded again.
pub fn index(config: &Config, force: bool) -> Result<IndexReport> {
    ensure_documents(config)?;
    eprintln!("Updating the embedding index...");
    runtime()?.block_on(async move {
        let model = embedding_model(config).await?;
        let (_index, report) = load_or_build_index(config, model, force).await?;
        Ok(report)
    })
}

/// Download everything `ask` needs (`astro-hd models install`).
///
/// An explicit request always downloads, even when `auto_pull_models` is disabled.
pub fn install(config: &Config) -> Result<()> {
    let mut config = config.clone();
    config.rag.auto_pull_models = true;

    runtime()?.block_on(async move {
        embedding_model(&config).await?;
        println!("Embedding model ready: {}", config.rag.local_embed_model);
        let dir = crate::llama::ensure_installed(&config).await?;
        println!(
            "llama.cpp ready: {} ({})",
            crate::llama::resolve(&config.rag)?.label(),
            dir.display()
        );
        let dir = crate::local::ensure_chat_model(&config).await?;
        println!(
            "Chat model ready: {} ({})",
            crate::local::chat_model_name(),
            dir.display()
        );
        Ok(())
    })
}

/// One RAG artifact managed through `models`.
pub struct Component {
    pub name: &'static str,
    pub detail: String,
    pub path: PathBuf,
    pub bytes: u64,
    pub installed: bool,
}

/// Installed state of every RAG artifact.
pub fn components(config: &Config) -> Vec<Component> {
    let embeddings = crate::local::embedding_cache_dir(config);
    let embeddings_bytes = dir_size(&embeddings);
    let chat = crate::local::chat_model_dir(config);
    let llama = crate::llama::root_dir(config);
    let builds = crate::llama::installed_builds(config);

    vec![
        Component {
            name: "Embeddings",
            detail: config.rag.local_embed_model.clone(),
            installed: embeddings_bytes > 0,
            bytes: embeddings_bytes,
            path: embeddings,
        },
        Component {
            name: "Chat model",
            detail: crate::local::chat_model_name().to_string(),
            installed: chat.join("model.gguf").exists(),
            bytes: dir_size(&chat),
            path: chat,
        },
        Component {
            name: "llama.cpp",
            detail: if builds.is_empty() {
                "not installed".to_string()
            } else {
                builds.join(", ")
            },
            installed: !builds.is_empty(),
            bytes: dir_size(&llama),
            path: llama,
        },
    ]
}

/// Delete every RAG artifact and return the number of freed bytes.
///
/// The vector index is kept: it is derived from the knowledge base and stays
/// valid when the same embedding model is installed again.
pub fn remove(config: &Config) -> Result<u64> {
    let directories = [
        crate::local::embedding_cache_dir(config),
        crate::local::chat_model_dir(config),
        crate::llama::root_dir(config),
    ];

    let mut freed = 0;
    for directory in directories {
        if !directory.exists() {
            continue;
        }
        freed += dir_size(&directory);
        std::fs::remove_dir_all(&directory)
            .with_context(|| format!("Failed to remove {}", directory.display()))?;
    }
    Ok(freed)
}

/// Size of a file or folder in bytes.
pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0;
    let mut pending = vec![path.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.filter_map(|entry| entry.ok()) {
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            if metadata.is_dir() {
                pending.push(entry.path());
            } else {
                total += metadata.len();
            }
        }
    }
    total
}

/// Human-readable size, e.g. `2.3 GB`.
pub fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// Retrieval-only preview of the knowledge base.
pub fn search(config: &Config, query: &str, top_k: Option<usize>) -> Result<Vec<SearchHit>> {
    ensure_documents(config)?;
    let query = query.to_string();
    let top_k = top_k.unwrap_or(config.rag.top_k).max(1) as u64;

    runtime()?.block_on(async move {
        let model = embedding_model(config).await?;
        let (index, _report) = load_or_build_index(config, model, false).await?;
        search_hits(&index, &query, top_k).await
    })
}

async fn search_hits<M>(
    index: &InMemoryVectorIndex<M, ChunkDoc>,
    query: &str,
    top_k: u64,
) -> Result<Vec<SearchHit>>
where
    M: EmbeddingModel,
{
    let request = VectorSearchRequest::builder()
        .query(query)
        .samples(top_k)
        .build();
    let results = index.top_n::<ChunkDoc>(request).await?;

    Ok(results
        .into_iter()
        .map(|(score, _id, chunk)| SearchHit {
            source: chunk.source,
            score,
            text: chunk.text,
        })
        .collect())
}

/// Run one composed RAG query.
pub fn ask(config: &Config, options: AskOptions) -> Result<AskAnswer> {
    ensure_documents(config)?;
    let spec = resolve_query_scenario(config, &options.query_scenario).ok_or_else(|| {
        anyhow::anyhow!(
            "Unknown query scenario: '{}'. Available: {}",
            options.query_scenario,
            crate::query::available_query_scenarios(config).join(", ")
        )
    })?;

    let question = options
        .question
        .filter(|q| !q.trim().is_empty())
        .or(spec.default_question.clone())
        .or_else(|| {
            spec.question_key()
                .map(|key| rust_i18n::t!(key).to_string())
        })
        .unwrap_or_else(|| rust_i18n::t!("query.question.default").to_string());

    let render = options.chart.unwrap_or(RenderOptions {
        scenarios: spec.scenarios.clone(),
        detail: spec.detail,
    });

    let chart_json = build_chart_context(
        &options.birth,
        &render,
        &options.lang,
        config.rag.max_chart_chars,
    )?;

    let custom_prompt = spec.system_prompt.clone();
    let top_k = options.top_k.unwrap_or(config.rag.top_k).max(1) as u64;
    let scenario_id = spec.id.clone();

    runtime()?.block_on(async move {
        let embed_model = embedding_model(config).await?;
        let (index, _report) = load_or_build_index(config, embed_model, false).await?;

        let (knowledge, sources) = knowledge_context(&index, &question, top_k).await?;
        let context = format!(
            "Knowledge base fragments:\n\n{}Human Design chart (JSON):\n{}",
            knowledge, chart_json
        );

        let server = crate::runtime::llama_endpoint(config).await?;
        let client = openai::CompletionsClient::builder()
            .api_key("none")
            .base_url(server.base_url())
            .build()
            .context("Failed to create the llama.cpp client")?;
        let agent = AgentBuilder::new(client.completion_model("local"))
            .preamble(&system_prompt(custom_prompt.as_deref()))
            .context(&context)
            .additional_params(serde_json::json!({
                "chat_template_kwargs": { "enable_thinking": false }
            }))
            .build();
        eprintln!(
            "Generating the answer with llama.cpp ({})...",
            server.backend()
        );
        let answer = agent.prompt(&question).await?;

        Ok(AskAnswer {
            scenario: scenario_id,
            question,
            answer,
            sources,
        })
    })
}

/// Retrieve fragments and build the knowledge part of the prompt.
async fn knowledge_context<M>(
    index: &InMemoryVectorIndex<M, ChunkDoc>,
    question: &str,
    top_k: u64,
) -> Result<(String, Vec<SourceRef>)>
where
    M: EmbeddingModel,
{
    let request = VectorSearchRequest::builder()
        .query(question)
        .samples(top_k)
        .build();
    let results = index.top_n::<ChunkDoc>(request).await?;

    let mut sources = Vec::new();
    let mut knowledge = String::new();
    for (score, _id, chunk) in &results {
        sources.push(SourceRef {
            source: chunk.source.clone(),
            score: *score,
        });
        knowledge.push_str(&format!("### Source: {}\n{}\n\n", chunk.source, chunk.text));
    }
    sources.sort_by(|a, b| b.score.total_cmp(&a.score));
    let mut seen = std::collections::HashSet::new();
    sources.retain(|source| seen.insert(source.source.clone()));

    Ok((knowledge, sources))
}

pub(crate) fn runtime() -> Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("Failed to start async runtime")
}

fn system_prompt(custom: Option<&str>) -> String {
    custom
        .map(str::to_string)
        .unwrap_or_else(|| rust_i18n::t!("query.system").to_string())
}

fn build_chart_context(
    birth: &BirthInput,
    render: &RenderOptions,
    lang: &str,
    max_chars: usize,
) -> Result<String> {
    let serialize = |detail: DetailLevel| -> Result<String> {
        let needs = ContentNeeds::for_output(&render.scenarios, detail);
        let chart = calc::build_chart(
            birth.year,
            birth.month,
            birth.day,
            birth.hour,
            birth.minute,
            birth.utc_offset,
            needs,
            lang,
        );
        serde_json::to_string_pretty(&chart).context("Failed to serialize chart")
    };

    let json = serialize(render.detail)?;
    if max_chars == 0 || json.chars().count() <= max_chars {
        return Ok(json);
    }

    // Prefer a valid compact chart over a silently truncated prompt.
    let compact = serialize(DetailLevel::Compact)?;
    if compact.chars().count() <= max_chars {
        return Ok(compact);
    }

    Ok(format!(
        "{}\n... [chart truncated]",
        head_chars(&compact, max_chars)
    ))
}

fn head_chars(text: &str, count: usize) -> &str {
    text.char_indices()
        .nth(count)
        .map(|(offset, _)| &text[..offset])
        .unwrap_or(text)
}

async fn load_or_build_index<M>(
    config: &Config,
    embed_model: M,
    force: bool,
) -> Result<(InMemoryVectorIndex<M, ChunkDoc>, IndexReport)>
where
    M: EmbeddingModel,
{
    let rag = &config.rag;
    let documents = crate::library::documents(config).map_err(anyhow::Error::msg)?;
    if documents.is_empty() {
        return Err(anyhow::anyhow!(
            "No documents registered. Add files with `astro-hd kb add <path>`."
        ));
    }

    let cache_path = cache_path(config);
    let mut cache = if force {
        IndexCache::new(rag)
    } else {
        read_cache(&cache_path)
            .filter(|cache| cache.matches(rag))
            .unwrap_or_else(|| IndexCache::new(rag))
    };

    let mut counts = BTreeMap::new();
    let mut rebuilt = false;
    let mut indexed_files = 0usize;

    for document in &documents {
        let file = Path::new(&document.path);
        let metadata = match std::fs::metadata(file) {
            Ok(metadata) => metadata,
            Err(_) => {
                eprintln!("Warning: skipping missing document {}", document.path);
                continue;
            }
        };
        let size = metadata.len();
        let modified = modified_secs(&metadata);

        if !force {
            if let Some(cached) = cache.files.get(&document.path) {
                if cached.size == size && cached.modified == modified {
                    counts.insert(document.path.clone(), cached.chunks.len());
                    indexed_files += 1;
                    continue;
                }
            }
        }

        let text = match std::fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) => {
                eprintln!("Warning: skipping {}: {}", document.path, e);
                continue;
            }
        };

        let texts = split_into_chunks(&text, rag.chunk_chars, rag.chunk_overlap);
        if texts.is_empty() {
            continue;
        }
        eprintln!("Indexing {} ({} chunks)...", document.path, texts.len());
        let embeddings = embed_texts(&embed_model, &texts).await?;
        let chunks: Vec<CachedChunk> = texts
            .into_iter()
            .zip(embeddings)
            .enumerate()
            .map(|(idx, (text, embedding))| CachedChunk {
                id: format!("{}#{}", document.id, idx),
                text,
                embedding: embedding.vec,
            })
            .collect();

        counts.insert(document.path.clone(), chunks.len());
        cache.files.insert(
            document.path.clone(),
            CachedFile {
                size,
                modified,
                chunks,
            },
        );
        rebuilt = true;
        indexed_files += 1;
    }

    // Drop embeddings of documents that are no longer registered.
    let registered: HashSet<&str> = documents.iter().map(|doc| doc.path.as_str()).collect();
    let before = cache.files.len();
    cache
        .files
        .retain(|key, _| registered.contains(key.as_str()));
    if cache.files.len() != before {
        rebuilt = true;
    }

    let chunks: usize = cache.files.values().map(|file| file.chunks.len()).sum();
    if chunks == 0 {
        return Err(anyhow::anyhow!(
            "Knowledge base has no text to index. Register documents with `astro-hd kb add <path>`."
        ));
    }

    if rebuilt || !cache_path.exists() {
        write_cache(&cache_path, &cache)?;
    }
    crate::library::set_chunk_counts(config, &counts);

    let report = IndexReport {
        files: indexed_files,
        chunks,
        reused: !rebuilt,
    };
    Ok((build_index(&cache, embed_model), report))
}

/// Remove the cached chunks of one document (called by `kb remove`).
pub(crate) fn forget_document(config: &Config, source: &str) {
    let path = cache_path(config);
    let Some(mut cache) = read_cache(&path) else {
        return;
    };
    if cache.files.remove(source).is_some() {
        let _ = write_cache(&path, &cache);
    }
}

async fn embed_texts<M>(embed_model: &M, texts: &[String]) -> Result<Vec<Embedding>>
where
    M: EmbeddingModel,
{
    const BATCH: usize = 32;
    const STEP: usize = 10;
    let total = texts.len();
    let interactive = std::io::IsTerminal::is_terminal(&std::io::stderr());
    let mut next_step = STEP;
    let mut out = Vec::with_capacity(total);

    for batch in texts.chunks(BATCH) {
        let embeddings = embed_model
            .embed_texts(batch.to_vec())
            .await
            .context("Failed to generate embeddings")?;
        if embeddings.len() != batch.len() {
            return Err(anyhow::anyhow!(
                "Embedding model returned {} embeddings for {} chunks",
                embeddings.len(),
                batch.len()
            ));
        }
        out.extend(embeddings);

        let done = out.len();
        let percent = done * 100 / total.max(1);
        if interactive {
            eprint!("\r    embedded {done}/{total} chunks ({percent}%)");
            if done == total {
                eprintln!();
            }
        } else if percent >= next_step || done == total {
            eprintln!("    embedded {done}/{total} chunks ({percent}%)");
            next_step = (percent / STEP + 1) * STEP;
        }
    }

    Ok(out)
}

fn build_index<M>(cache: &IndexCache, embed_model: M) -> InMemoryVectorIndex<M, ChunkDoc>
where
    M: EmbeddingModel,
{
    let documents = cache.files.iter().flat_map(|(source, file)| {
        file.chunks.iter().map(move |chunk| {
            (
                chunk.id.clone(),
                ChunkDoc {
                    id: chunk.id.clone(),
                    source: source.clone(),
                    text: chunk.text.clone(),
                },
                vec![Embedding {
                    document: chunk.text.clone(),
                    vec: chunk.embedding.clone(),
                }],
            )
        })
    });

    InMemoryVectorStore::from_documents_with_ids(documents).index(embed_model)
}

fn cache_path(config: &Config) -> PathBuf {
    config.rag_cache_dir().join("index.json")
}

fn read_cache(path: &Path) -> Option<IndexCache> {
    let content = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&content).ok()
}

fn write_cache(path: &Path, cache: &IndexCache) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create cache dir {}", parent.display()))?;
    }
    let content = serde_json::to_string(cache).context("Failed to serialize embedding cache")?;
    std::fs::write(path, content)
        .with_context(|| format!("Failed to write embedding cache {}", path.display()))
}

fn modified_secs(metadata: &std::fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn split_into_chunks(text: &str, max_chars: usize, overlap: usize) -> Vec<String> {
    let max_chars = max_chars.max(200);
    let overlap = overlap.min(max_chars / 2);

    let mut pieces = Vec::new();
    for paragraph in text.split("\n\n") {
        let paragraph = paragraph.trim();
        if paragraph.is_empty() {
            continue;
        }
        pieces.extend(split_paragraph(paragraph, max_chars));
    }

    let mut chunks = Vec::new();
    let mut current = String::new();

    for piece in pieces {
        if !current.is_empty() && current.chars().count() + piece.chars().count() + 2 > max_chars {
            chunks.push(current.clone());
            current = if overlap > 0 {
                let mut next = tail_chars(&current, overlap);
                next.push_str("\n\n");
                next
            } else {
                String::new()
            };
        }

        if !current.is_empty() && !current.ends_with("\n\n") {
            current.push_str("\n\n");
        }
        current.push_str(&piece);
    }

    if !current.trim().is_empty() {
        chunks.push(current);
    }

    chunks
}

fn split_paragraph(text: &str, max_chars: usize) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut start = 0;

    while start < text.len() {
        let end = text[start..]
            .char_indices()
            .nth(max_chars)
            .map(|(offset, _)| start + offset)
            .unwrap_or(text.len());
        pieces.push(text[start..end].to_string());
        start = end;
    }

    pieces
}

fn tail_chars(text: &str, count: usize) -> String {
    let total = text.chars().count();
    if total <= count {
        return text.to_string();
    }
    let skip = total - count;
    text.char_indices()
        .nth(skip)
        .map(|(offset, _)| text[offset..].to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chunks_respect_size_and_keep_overlap() {
        let text = "a".repeat(1000);
        let chunks = split_into_chunks(&text, 400, 100);
        assert!(chunks.len() >= 3);
        // A chunk may exceed the target by the overlap size plus the separator.
        assert!(chunks.iter().all(|chunk| chunk.chars().count() <= 502));
    }

    #[test]
    fn short_text_is_one_chunk() {
        let chunks = split_into_chunks("hello\n\nworld", 400, 100);
        assert_eq!(chunks.len(), 1);
    }

    #[test]
    fn tail_chars_never_splits_utf8() {
        let tail = tail_chars("привет мир", 4);
        assert_eq!(tail, " мир");
    }

    #[test]
    fn index_cache_is_keyed_by_the_embedding_model() {
        let rag = RagConfig::default();
        assert_eq!(embed_model_id(&rag), rag.local_embed_model.as_str());
    }
}
