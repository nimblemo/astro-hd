/// Document → Markdown conversion through the Firecrawl `/v2/parse` API.
///
/// Used by `kb add` for sources the RAG index cannot read directly (PDF, EPUB,
/// DOCX, HTML). The API key is taken from `rag.ocr.api_key` or from the
/// environment variable named by `rag.ocr.api_key_env` (`FIRECRAWL_API_KEY`).
use crate::config::OcrConfig;
use reqwest::multipart::{Form, Part};
use reqwest::StatusCode;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

/// Firecrawl rejects uploads larger than 50 MB.
const MAX_UPLOAD_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Deserialize)]
struct ParseResponse {
    #[serde(default)]
    success: bool,
    data: Option<ParseData>,
    error: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ParseData {
    markdown: Option<String>,
    warning: Option<String>,
}

/// Convert one local document into Markdown.
pub fn convert(path: &Path, config: &OcrConfig) -> Result<String, String> {
    let size = std::fs::metadata(path)
        .map_err(|e| format!("Failed to read {}: {}", path.display(), e))?
        .len();
    if size > MAX_UPLOAD_BYTES {
        return Err(format!(
            "{} is {} MB; the parser accepts files up to 50 MB",
            path.display(),
            size / (1024 * 1024)
        ));
    }

    let api_key = resolve_api_key(config)?;
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("Invalid file name: {}", path.display()))?
        .to_string();
    let bytes =
        std::fs::read(path).map_err(|e| format!("Failed to read {}: {}", path.display(), e))?;
    let options = options_json(path, config);
    let api_url = config.api_url.trim_end_matches('/').to_string();

    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(config.timeout_secs))
        .build()
        .map_err(|e| format!("Failed to create HTTP client: {}", e))?;

    let runtime = crate::rag::runtime().map_err(|e| format!("{:#}", e))?;
    runtime.block_on(async move {
        let file_part = Part::bytes(bytes)
            .file_name(file_name)
            .mime_str("application/octet-stream")
            .map_err(|e| format!("Failed to build upload: {}", e))?;
        let options_part = Part::text(options)
            .mime_str("application/json")
            .map_err(|e| format!("Failed to build upload: {}", e))?;
        let form = Form::new()
            .part("file", file_part)
            .part("options", options_part);

        let response = client
            .post(&api_url)
            .bearer_auth(&api_key)
            .multipart(form)
            .send()
            .await
            .map_err(|e| format!("Parse request failed: {}", describe(&e)))?;

        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|e| format!("Failed to read response: {}", e))?;

        if !status.is_success() {
            return Err(http_error(status, &body));
        }

        let parsed: ParseResponse =
            serde_json::from_str(&body).map_err(|e| format!("Unexpected parse response: {}", e))?;
        if !parsed.success {
            return Err(format!(
                "Parse error: {}",
                parsed.error.unwrap_or_else(|| "unknown error".to_string())
            ));
        }

        let data = parsed.data.ok_or("Parse returned no data")?;
        if let Some(warning) = data.warning {
            eprintln!("Warning: {}", warning);
        }
        data.markdown
            .filter(|markdown| !markdown.trim().is_empty())
            .ok_or_else(|| "Parse returned empty markdown".to_string())
    })
}

fn resolve_api_key(config: &OcrConfig) -> Result<String, String> {
    if let Some(key) = config
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|key| !key.is_empty())
    {
        return Ok(key.to_string());
    }
    match std::env::var(&config.api_key_env) {
        Ok(key) if !key.trim().is_empty() => Ok(key.trim().to_string()),
        _ => Err(format!(
            "API key not found: run `astro-hd config --set-ocr-key <KEY>` or set {}",
            config.api_key_env
        )),
    }
}

/// Multipart `options` field. PDF-specific settings are only sent for PDFs.
fn options_json(path: &Path, config: &OcrConfig) -> String {
    let extension = path
        .extension()
        .and_then(|ext| ext.to_str())
        .unwrap_or_default();
    let mut options = serde_json::Map::new();
    options.insert("formats".to_string(), serde_json::json!(["markdown"]));

    if extension.eq_ignore_ascii_case("pdf") {
        let mode = match config.mode.to_ascii_lowercase().as_str() {
            "fast" => "fast",
            "ocr" => "ocr",
            _ => "auto",
        };
        let mut pdf = serde_json::Map::new();
        pdf.insert("type".to_string(), serde_json::json!("pdf"));
        pdf.insert("mode".to_string(), serde_json::json!(mode));
        if let Some(max_pages) = config.max_pages {
            pdf.insert("maxPages".to_string(), serde_json::json!(max_pages));
        }
        options.insert("parsers".to_string(), serde_json::json!([pdf]));
    }

    serde_json::Value::Object(options).to_string()
}

/// Transport errors from `reqwest` hide the real cause; append the source chain.
fn describe(error: &reqwest::Error) -> String {
    let mut message = error.to_string();
    let mut source = std::error::Error::source(error);
    while let Some(cause) = source {
        let text = cause.to_string();
        if !message.contains(&text) {
            message.push_str(" — ");
            message.push_str(&text);
        }
        source = cause.source();
    }
    message
}

fn http_error(status: StatusCode, body: &str) -> String {
    let hint = match status.as_u16() {
        401 | 403 => "check the API key (`astro-hd config --set-ocr-key`)",
        402 => "the account has no credits left",
        429 => "rate limit exceeded, retry later",
        _ => "unexpected response",
    };
    format!(
        "Parse HTTP {}: {} — {}",
        status.as_u16(),
        hint,
        summarize(body)
    )
}

fn summarize(body: &str) -> String {
    let text: String = body.trim().chars().take(300).collect();
    if text.is_empty() {
        "empty body".to_string()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_options_enable_pdf_parser() {
        let options = options_json(Path::new("book.PDF"), &OcrConfig::default());
        let value: serde_json::Value = serde_json::from_str(&options).unwrap();
        assert_eq!(value["formats"][0], "markdown");
        assert_eq!(value["parsers"][0]["type"], "pdf");
        assert_eq!(value["parsers"][0]["mode"], "auto");
        assert!(value["parsers"][0].get("maxPages").is_none());
    }

    #[test]
    fn other_documents_skip_pdf_parser() {
        let options = options_json(Path::new("book.docx"), &OcrConfig::default());
        let value: serde_json::Value = serde_json::from_str(&options).unwrap();
        assert!(value.get("parsers").is_none());
    }

    #[test]
    fn max_pages_is_passed_through() {
        let config = OcrConfig {
            max_pages: Some(10),
            ..OcrConfig::default()
        };
        let options = options_json(Path::new("book.pdf"), &config);
        let value: serde_json::Value = serde_json::from_str(&options).unwrap();
        assert_eq!(value["parsers"][0]["maxPages"], 10);
    }
}
