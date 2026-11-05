/// Model cache: the GGUF chat checkpoint used by llama.cpp and the in-process
/// embeddings used for retrieval.
///
/// Embeddings come from `fastembed` (ONNX, downloaded once by the crate itself);
/// the chat model is a validated GGUF checkpoint downloaded here and served by
/// `llama-server`. Model files live in the application data directory.
use crate::config::Config;
use anyhow::{anyhow, Context, Result};
use rig_fastembed::{
    Client as FastembedClient, EmbeddingModel as FastembedEmbedding, FastembedModel,
};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Validated local chat profile.
const QWEN3_4B: &str = "qwen3-4b-q4-k-m";

struct Artifact {
    name: &'static str,
    url: &'static str,
    sha256: &'static str,
    size: u64,
}

const QWEN3_4B_ARTIFACTS: &[Artifact] = &[
    Artifact {
        name: "config.json",
        url: "https://huggingface.co/Qwen/Qwen3-4B/resolve/1cfa9a7208912126459214e8b04321603b3df60c/config.json",
        sha256: "8ba006f74fecfaaeb392872a60f4a480e7ec9860153d2e1b769ec81f9a147f8a",
        size: 726,
    },
    Artifact {
        name: "tokenizer.json",
        url: "https://huggingface.co/Qwen/Qwen3-4B/resolve/1cfa9a7208912126459214e8b04321603b3df60c/tokenizer.json",
        sha256: "aeb13307a71acd8fe81861d94ad54ab689df773318809eed3cbe794b4492dae4",
        size: 11_422_654,
    },
    Artifact {
        name: "model.gguf",
        url: "https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/bc640142c66e1fdd12af0bd68f40445458f3869b/Qwen3-4B-Q4_K_M.gguf",
        sha256: "7485fe6f11af29433bc51cab58009521f205840f5b4ae3a32fa7f92e8534fdf5",
        size: 2_497_280_256,
    },
];

/// Folder that holds the artifacts of the local chat profile.
pub fn chat_model_dir(config: &Config) -> PathBuf {
    config.rag_cache_dir().join("models").join(QWEN3_4B)
}

/// Folder where fastembed caches the embedding model.
pub fn embedding_cache_dir(config: &Config) -> PathBuf {
    config.rag_cache_dir().join("fastembed")
}

/// Model name reported in logs and `models pull` output.
pub fn chat_model_name() -> &'static str {
    QWEN3_4B
}

/// Download the missing chat-model artifacts (no-op when everything is present).
pub async fn ensure_chat_model(config: &Config) -> Result<PathBuf> {
    let artifacts = QWEN3_4B_ARTIFACTS;
    let dir = chat_model_dir(config);
    let missing: Vec<&Artifact> = artifacts
        .iter()
        .filter(|artifact| !is_ready(&dir, artifact))
        .collect();
    if missing.is_empty() {
        return Ok(dir);
    }
    if !config.rag.auto_pull_models {
        return Err(anyhow!(
            "Local model files are missing in {}. Run `astro-hd models install` or set rag.auto_pull_models = true.",
            dir.display()
        ));
    }

    std::fs::create_dir_all(&dir)
        .with_context(|| format!("Failed to create model folder {}", dir.display()))?;
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(120))
        .timeout(Duration::from_secs(6 * 60 * 60))
        .build()
        .context("Failed to create HTTP client for model download")?;

    for artifact in missing {
        download(&client, artifact, &dir).await?;
    }
    Ok(dir)
}

/// Build the fastembed embedding model (downloads the ONNX model on first use).
///
/// `rig-fastembed` always uses fastembed's default relative cache folder, so the
/// working directory is switched to the application data folder while the model
/// is initialized, then restored.
pub async fn embedding_model(name: String, cache_dir: PathBuf) -> Result<FastembedEmbedding> {
    tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&cache_dir)
            .with_context(|| format!("Failed to create {}", cache_dir.display()))?;
        let previous = std::env::current_dir().ok();
        std::env::set_current_dir(&cache_dir)
            .with_context(|| format!("Failed to enter {}", cache_dir.display()))?;
        let result = load_embedding_model(name);
        if let Some(previous) = previous {
            let _ = std::env::set_current_dir(previous);
        }
        result
    })
    .await
    .context("Embedding model loading task failed")?
}

fn load_embedding_model(name: String) -> Result<FastembedEmbedding> {
    let model = fastembed_model(&name)?;
    FastembedClient::new()
        .embedding_model(&model)
        .map_err(|e| anyhow!("Failed to load local embedding model: {}", e))
}

fn fastembed_model(name: &str) -> Result<FastembedModel> {
    match name {
        "all-minilm-l6-v2" => Ok(FastembedModel::AllMiniLML6V2),
        "all-minilm-l6-v2-q" => Ok(FastembedModel::AllMiniLML6V2Q),
        "bge-small-en-v1.5" => Ok(FastembedModel::BGESmallENV15),
        "multilingual-e5-small" => Ok(FastembedModel::MultilingualE5Small),
        other => Err(anyhow!(
            "Unsupported local embedding model '{}'. Supported: multilingual-e5-small, all-minilm-l6-v2, all-minilm-l6-v2-q, bge-small-en-v1.5",
            other
        )),
    }
}

fn is_ready(dir: &Path, artifact: &Artifact) -> bool {
    std::fs::metadata(dir.join(artifact.name))
        .map(|metadata| metadata.len() == artifact.size)
        .unwrap_or(false)
}

async fn download(client: &reqwest::Client, artifact: &Artifact, dir: &Path) -> Result<()> {
    let target = dir.join(artifact.name);
    let partial = dir.join(format!("{}.part", artifact.name));

    let mut downloaded = std::fs::metadata(&partial)
        .map(|meta| meta.len())
        .unwrap_or(0);
    if downloaded > artifact.size {
        let _ = std::fs::remove_file(&partial);
        downloaded = 0;
    }

    let resume_note = if downloaded > 0 {
        format!(
            ", resuming at {:.0} MB",
            downloaded as f64 / (1024.0 * 1024.0)
        )
    } else {
        String::new()
    };
    eprintln!(
        "Downloading {} ({:.1} MB){}",
        artifact.name,
        artifact.size as f64 / (1024.0 * 1024.0),
        resume_note
    );

    let mut request = client.get(artifact.url);
    if downloaded > 0 {
        request = request.header(reqwest::header::RANGE, format!("bytes={}-", downloaded));
    }
    let mut response = request
        .send()
        .await
        .with_context(|| format!("Failed to download {}", artifact.url))?
        .error_for_status()
        .with_context(|| format!("Download rejected for {}", artifact.url))?;

    // A server that ignores the Range header sends the whole body again.
    let resumed = response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
    let mut hasher = Sha256::new();
    let mut file = if downloaded > 0 && resumed {
        hash_existing(&partial, &mut hasher)?;
        std::fs::OpenOptions::new()
            .append(true)
            .open(&partial)
            .with_context(|| format!("Failed to open {}", partial.display()))?
    } else {
        downloaded = 0;
        std::fs::File::create(&partial)
            .with_context(|| format!("Failed to create {}", partial.display()))?
    };

    let mut next_report = (downloaded / (64 * 1024 * 1024) + 1) * 64 * 1024 * 1024;
    while let Some(chunk) = response.chunk().await.with_context(|| {
        format!(
            "Download of {} was interrupted; run the command again to resume",
            artifact.name
        )
    })? {
        hasher.update(&chunk);
        file.write_all(&chunk)
            .with_context(|| format!("Failed to write {}", partial.display()))?;
        downloaded += chunk.len() as u64;
        if downloaded >= next_report {
            eprintln!(
                "  {:.0}/{:.0} MB ({}%)",
                downloaded as f64 / (1024.0 * 1024.0),
                artifact.size as f64 / (1024.0 * 1024.0),
                downloaded * 100 / artifact.size.max(1)
            );
            next_report += 64 * 1024 * 1024;
        }
    }
    file.flush().ok();
    drop(file);

    if downloaded != artifact.size {
        return Err(anyhow!(
            "{}: expected {} bytes, got {}. Re-run to resume.",
            artifact.name,
            artifact.size,
            downloaded
        ));
    }
    eprintln!("  verifying {}", artifact.name);
    let digest = format!("{:x}", hasher.finalize());
    if digest != artifact.sha256 {
        let _ = std::fs::remove_file(&partial);
        return Err(anyhow!(
            "{}: checksum mismatch (expected {}, got {})",
            artifact.name,
            artifact.sha256,
            digest
        ));
    }

    std::fs::rename(&partial, &target)
        .with_context(|| format!("Failed to install {}", target.display()))?;
    eprintln!("  saved {}", target.display());
    Ok(())
}

fn hash_existing(path: &Path, hasher: &mut Sha256) -> Result<()> {
    let mut file = std::fs::File::open(path)
        .with_context(|| format!("Failed to reopen {}", path.display()))?;
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .with_context(|| format!("Failed to read {}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supported_embedding_models_are_mapped() {
        assert!(fastembed_model("multilingual-e5-small").is_ok());
        assert!(fastembed_model("all-minilm-l6-v2").is_ok());
        assert!(fastembed_model("bge-small-en-v1.5").is_ok());
        assert!(fastembed_model("no-such-model").is_err());
    }

    #[test]
    fn model_folder_follows_the_data_dir() {
        let config = Config::default();
        let dir = chat_model_dir(&config);
        assert!(dir.starts_with(config.rag_cache_dir()));
        assert!(dir.ends_with(QWEN3_4B));
    }
}
