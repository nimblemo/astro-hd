/// Document registry for the RAG knowledge base.
///
/// Documents stay where they are on disk: the registry stores absolute paths to
/// the Markdown/text files that are indexed. Converted documents (PDF, EPUB,
/// DOCX, …) are written as Markdown into the application data directory and
/// registered by that path.
///
/// Registry and index live in the platform data directory
/// (`Config::rag_cache_dir()`), e.g. `%APPDATA%\nimblemo\astro-hd\data\rag`.
use crate::config::Config;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Extensions indexed as-is (UTF-8 text).
pub const SUPPORTED_EXTENSIONS: &[&str] = &["md", "markdown", "txt"];

/// Documents converted to Markdown on `kb add`.
pub const CONVERTIBLE_EXTENSIONS: &[&str] = &[
    "pdf", "docx", "doc", "docm", "odt", "rtf", "epub", "html", "htm", "xhtml",
];

const REGISTRY_VERSION: u32 = 1;

/// One registered document (path points to the indexed Markdown/text file).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentRecord {
    /// Stable short identifier, derived from the document path.
    pub id: String,
    /// Absolute path to the indexed `.md` / `.markdown` / `.txt` file.
    pub path: String,
    /// Original file for converted documents (PDF, EPUB, DOCX, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    pub size: u64,
    /// Modification time, seconds since the Unix epoch.
    pub modified: u64,
    /// Registration time, seconds since the Unix epoch.
    pub added_at: u64,
    /// Number of indexed chunks (0 means "not indexed yet").
    #[serde(default)]
    pub chunks: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Registry {
    pub version: u32,
    #[serde(default)]
    pub documents: Vec<DocumentRecord>,
}

impl Default for Registry {
    fn default() -> Self {
        Self {
            version: REGISTRY_VERSION,
            documents: Vec::new(),
        }
    }
}

/// Freshness of a registered document relative to the file on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentState {
    Ok,
    Stale,
    Missing,
}

#[derive(Debug, Clone)]
pub struct DocumentStatus {
    pub record: DocumentRecord,
    pub state: DocumentState,
}

#[derive(Debug, Clone)]
pub struct VerifyEntry {
    pub record: DocumentRecord,
    pub problem: Option<String>,
}

#[derive(Debug, Default)]
pub struct AddReport {
    pub added: Vec<DocumentRecord>,
    pub updated: Vec<DocumentRecord>,
}

/// Folder that holds `registry.json`, `index.json` and `converted/`.
pub fn data_dir(config: &Config) -> PathBuf {
    config.rag_cache_dir()
}

pub fn registry_file(config: &Config) -> PathBuf {
    data_dir(config).join("registry.json")
}

pub fn converted_dir(config: &Config) -> PathBuf {
    data_dir(config).join("converted")
}

/// Load the registry; a missing file is an empty registry.
pub fn load_registry(config: &Config) -> Result<Registry, String> {
    let path = registry_file(config);
    if !path.exists() {
        return Ok(Registry::default());
    }
    let content = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read {}: {}", path.display(), e))?;
    serde_json::from_str(&content)
        .map_err(|e| format!("Invalid registry {}: {}", path.display(), e))
}

pub fn save_registry(config: &Config, registry: &Registry) -> Result<(), String> {
    let path = registry_file(config);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {}", parent.display(), e))?;
    }
    let content = serde_json::to_string_pretty(registry)
        .map_err(|e| format!("Failed to serialize registry: {}", e))?;
    fs::write(&path, content).map_err(|e| format!("Failed to write {}: {}", path.display(), e))
}

/// Registered documents (used by the indexer).
pub fn documents(config: &Config) -> Result<Vec<DocumentRecord>, String> {
    Ok(load_registry(config)?.documents)
}

/// Register a file or every supported file inside a directory.
pub fn add(config: &Config, source: &Path, force: bool) -> Result<AddReport, String> {
    if !source.exists() {
        return Err(format!("Source not found: {}", source.display()));
    }

    let mut sources = Vec::new();
    if source.is_dir() {
        collect_sources(config, source, &mut sources)?;
    } else {
        sources.push(source.to_path_buf());
    }

    if sources.is_empty() {
        return Err(format!(
            "No supported documents found in {}",
            source.display()
        ));
    }

    let mut registry = load_registry(config)?;
    let mut report = AddReport::default();
    for path in sources {
        let (record, added) = register_one(config, &mut registry, &path, force)?;
        if added {
            report.added.push(record);
        } else {
            report.updated.push(record);
        }
    }
    save_registry(config, &registry)?;
    Ok(report)
}

/// Status of every registered document.
pub fn list(config: &Config) -> Result<Vec<DocumentStatus>, String> {
    Ok(load_registry(config)?
        .documents
        .into_iter()
        .map(|record| DocumentStatus {
            state: state_of(&record),
            record,
        })
        .collect())
}

/// Deep check: missing files, changed files and files that cannot be read.
pub fn verify(config: &Config) -> Result<Vec<VerifyEntry>, String> {
    let registry = load_registry(config)?;
    Ok(registry
        .documents
        .into_iter()
        .map(|record| {
            let path = Path::new(&record.path);
            let problem = match fs::metadata(path) {
                Err(_) => Some("file is missing".to_string()),
                Ok(metadata) => {
                    if metadata.len() != record.size || modified_secs(&metadata) != record.modified
                    {
                        Some("file changed since it was indexed".to_string())
                    } else {
                        match fs::read_to_string(path) {
                            Ok(_) => None,
                            Err(e) => Some(format!("cannot read file: {}", e)),
                        }
                    }
                }
            };
            VerifyEntry { record, problem }
        })
        .collect())
}

/// Remove a document from the registry and from the index.
///
/// The selector may be the document id, an exact path, the original file of a
/// converted document, or a unique path suffix.
pub fn remove(config: &Config, selector: &str) -> Result<DocumentRecord, String> {
    let mut registry = load_registry(config)?;
    let matches = matching_indices(&registry, selector);
    if matches.is_empty() {
        return Err(format!("Document not found: {}", selector));
    }
    if matches.len() > 1 {
        let ids: Vec<String> = matches
            .iter()
            .map(|idx| {
                let doc = &registry.documents[*idx];
                format!("{} ({})", doc.id, doc.path)
            })
            .collect();
        return Err(format!(
            "Ambiguous document: '{}' matches {}",
            selector,
            ids.join(", ")
        ));
    }

    let document = registry.documents.remove(matches[0]);
    save_registry(config, &registry)?;

    // Remove the generated Markdown of a converted document, never the source.
    if document.origin.is_some() {
        let converted = converted_dir(config);
        let path = PathBuf::from(&document.path);
        if path.starts_with(&converted) {
            let _ = fs::remove_file(&path);
        }
    }

    #[cfg(feature = "rag")]
    crate::rag::forget_document(config, &document.path);

    Ok(document)
}

/// Store chunk counts produced by the indexer (best effort).
pub fn set_chunk_counts(config: &Config, counts: &BTreeMap<String, usize>) {
    let Ok(mut registry) = load_registry(config) else {
        return;
    };
    let mut changed = false;
    for document in &mut registry.documents {
        if let Some(count) = counts.get(&document.path) {
            if document.chunks != *count {
                document.chunks = *count;
                changed = true;
            }
        }
    }
    if changed {
        let _ = save_registry(config, &registry);
    }
}

fn register_one(
    config: &Config,
    registry: &mut Registry,
    source: &Path,
    force: bool,
) -> Result<(DocumentRecord, bool), String> {
    let canonical = fs::canonicalize(source)
        .map_err(|e| format!("Failed to resolve {}: {}", source.display(), e))?;
    let key = path_string(&canonical);

    if is_supported(&canonical) {
        let metadata = fs::metadata(&canonical)
            .map_err(|e| format!("Failed to read {}: {}", canonical.display(), e))?;
        let record = DocumentRecord {
            id: doc_id(&key),
            path: key,
            origin: None,
            size: metadata.len(),
            modified: modified_secs(&metadata),
            added_at: now_secs(),
            chunks: 0,
        };
        Ok(upsert(registry, record))
    } else if is_convertible(&canonical) {
        if !conversion_available(config) {
            return Err(unsupported_message(&canonical));
        }
        let id = doc_id(&key);
        let target = registry
            .documents
            .iter()
            .find(|doc| doc.id == id)
            .and_then(|doc| doc.origin.as_ref().map(|_| PathBuf::from(&doc.path)))
            .unwrap_or_else(|| generated_path(config, &id, &canonical));

        if force || !target.exists() {
            convert_document(config, &canonical, &target)?;
        }

        let metadata = fs::metadata(&target)
            .map_err(|e| format!("Failed to read {}: {}", target.display(), e))?;
        let record = DocumentRecord {
            id,
            path: path_string(&target),
            origin: Some(key),
            size: metadata.len(),
            modified: modified_secs(&metadata),
            added_at: now_secs(),
            chunks: 0,
        };
        Ok(upsert(registry, record))
    } else {
        Err(unsupported_message(&canonical))
    }
}

fn upsert(registry: &mut Registry, record: DocumentRecord) -> (DocumentRecord, bool) {
    if let Some(existing) = registry
        .documents
        .iter_mut()
        .find(|doc| doc.id == record.id)
    {
        let changed = existing.path != record.path
            || existing.size != record.size
            || existing.modified != record.modified;
        existing.path = record.path;
        existing.origin = record.origin;
        existing.size = record.size;
        existing.modified = record.modified;
        if changed {
            existing.chunks = 0;
        }
        return (existing.clone(), false);
    }
    registry.documents.push(record.clone());
    (record, true)
}

fn matching_indices(registry: &Registry, selector: &str) -> Vec<usize> {
    let canonical = fs::canonicalize(selector)
        .ok()
        .map(|path| path_string(&path));
    let mut indices = Vec::new();

    for (idx, doc) in registry.documents.iter().enumerate() {
        let path_match = doc.id == selector
            || doc.path == selector
            || doc.origin.as_deref() == Some(selector)
            || canonical.as_deref() == Some(doc.path.as_str())
            || canonical
                .as_deref()
                .is_some_and(|value| doc.origin.as_deref() == Some(value))
            || Path::new(&doc.path) == Path::new(selector)
            || doc.path.ends_with(selector)
            || doc
                .origin
                .as_deref()
                .is_some_and(|origin| origin.ends_with(selector));
        if path_match {
            indices.push(idx);
        }
    }
    indices
}

fn state_of(record: &DocumentRecord) -> DocumentState {
    match fs::metadata(&record.path) {
        Err(_) => DocumentState::Missing,
        Ok(metadata) => {
            if metadata.len() != record.size || modified_secs(&metadata) != record.modified {
                DocumentState::Stale
            } else {
                DocumentState::Ok
            }
        }
    }
}

fn collect_sources(config: &Config, source: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    let entries =
        fs::read_dir(source).map_err(|e| format!("Failed to read {}: {}", source.display(), e))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("Failed to read {}: {}", source.display(), e))?;
        let path = entry.path();
        if path.is_dir() {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            if matches!(name, ".git" | "target" | "node_modules") {
                continue;
            }
            collect_sources(config, &path, out)?;
        } else if is_supported(&path) || (is_convertible(&path) && conversion_available(config)) {
            out.push(path);
        }
    }
    Ok(())
}

fn generated_path(config: &Config, id: &str, source: &Path) -> PathBuf {
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("document");
    converted_dir(config).join(format!("{}-{}.md", id, stem))
}

fn unsupported_message(path: &Path) -> String {
    format!(
        "Unsupported file type: {} (text: .md, .markdown, .txt; convertible: .pdf, .docx, .doc, .odt, .rtf, .epub, .html)",
        path.display()
    )
}

#[cfg(feature = "rag")]
fn conversion_available(config: &Config) -> bool {
    config.rag.ocr.enabled
}

#[cfg(not(feature = "rag"))]
fn conversion_available(_config: &Config) -> bool {
    false
}

#[cfg(feature = "rag")]
fn convert_document(config: &Config, from: &Path, to: &Path) -> Result<(), String> {
    let size = fs::metadata(from).map(|meta| meta.len()).unwrap_or(0);
    eprintln!(
        "Converting {} -> {} (mode: {}, {:.1} MB)",
        path_string(from),
        path_string(to),
        config.rag.ocr.mode,
        size as f64 / (1024.0 * 1024.0)
    );
    let started = std::time::Instant::now();
    let markdown = crate::ocr::convert(from, &config.rag.ocr)?;
    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create {}: {}", parent.display(), e))?;
    }
    fs::write(to, &markdown).map_err(|e| format!("Failed to write {}: {}", to.display(), e))?;
    eprintln!(
        "  converted to {:.1} MB of Markdown in {:.1}s",
        markdown.len() as f64 / (1024.0 * 1024.0),
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

#[cfg(not(feature = "rag"))]
fn convert_document(_config: &Config, from: &Path, _to: &Path) -> Result<(), String> {
    Err(format!(
        "Document conversion is not available in this build: {}",
        from.display()
    ))
}

#[cfg(feature = "rag")]
fn is_convertible(path: &Path) -> bool {
    extension(path)
        .map(|ext| CONVERTIBLE_EXTENSIONS.contains(&ext.as_str()))
        .unwrap_or(false)
}

#[cfg(not(feature = "rag"))]
fn is_convertible(_path: &Path) -> bool {
    false
}

fn is_supported(path: &Path) -> bool {
    extension(path)
        .map(|ext| SUPPORTED_EXTENSIONS.contains(&ext.as_str()))
        .unwrap_or(false)
}

fn extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
}

/// Stable 48-bit id (FNV-1a), independent of the Rust version.
fn doc_id(key: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{:012x}", hash & 0xffff_ffff_ffff)
}

fn path_string(path: &Path) -> String {
    let text = path.to_string_lossy();
    // `canonicalize` returns verbatim paths on Windows (`\\?\C:\...`).
    let text = match text.strip_prefix(r"\\?\UNC\") {
        Some(rest) => format!(r"\\{}", rest),
        None => text
            .strip_prefix(r"\\?\")
            .map(str::to_string)
            .unwrap_or_else(|| text.to_string()),
    };
    text.replace('\\', "/")
}

fn modified_secs(metadata: &fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_stable_and_unique() {
        assert_eq!(doc_id("C:/books/a.md"), doc_id("C:/books/a.md"));
        assert_ne!(doc_id("C:/books/a.md"), doc_id("C:/books/b.md"));
        assert_eq!(doc_id("C:/books/a.md").len(), 12);
    }

    #[test]
    fn supported_extensions_are_case_insensitive() {
        assert!(is_supported(Path::new("notes.MD")));
        assert!(is_supported(Path::new("book.markdown")));
        assert!(is_supported(Path::new("book.txt")));
        assert!(!is_supported(Path::new("book.pdf")));
    }

    #[cfg(feature = "rag")]
    #[test]
    fn pdf_is_convertible() {
        assert!(is_convertible(Path::new("book.PDF")));
        assert!(is_convertible(Path::new("book.docx")));
        assert!(is_convertible(Path::new("book.epub")));
        assert!(!is_convertible(Path::new("book.md")));
    }

    #[test]
    fn selector_matches_id_path_and_suffix() {
        let registry = Registry {
            version: REGISTRY_VERSION,
            documents: vec![DocumentRecord {
                id: "abc123".to_string(),
                path: "C:/books/venus.md".to_string(),
                origin: None,
                size: 10,
                modified: 1,
                added_at: 1,
                chunks: 0,
            }],
        };
        assert_eq!(matching_indices(&registry, "abc123"), vec![0]);
        assert_eq!(matching_indices(&registry, "C:/books/venus.md"), vec![0]);
        assert_eq!(matching_indices(&registry, "venus.md"), vec![0]);
        assert!(matching_indices(&registry, "mars.md").is_empty());
    }

    #[test]
    fn generated_paths_live_in_converted_dir() {
        let config = Config::default();
        let path = generated_path(&config, "abc123", Path::new("C:/books/venus.pdf"));
        assert!(path.starts_with(converted_dir(&config)));
        assert!(path.to_string_lossy().ends_with("abc123-venus.md"));
    }
}
