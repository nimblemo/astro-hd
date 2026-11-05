/// Supervised llama.cpp backend.
///
/// Downloads a prebuilt `llama-server` for the current platform (no compiler or
/// CUDA toolkit needed on the host), picks a GPU build when one is detected and
/// starts it on a free local port. The server is normally owned by the
/// background runtime (`crate::runtime`) and reused across `ask` calls; the
/// one-shot fallback stops it on drop.
use crate::config::{Config, RagConfig};
use anyhow::{anyhow, Context, Result};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Pinned llama.cpp release; assets are verified by SHA-256 before use.
const LLAMA_TAG: &str = "b9786";
const DOWNLOAD_ROOT: &str = "https://github.com/ggml-org/llama.cpp/releases/download";
const STARTUP_TIMEOUT: Duration = Duration::from_secs(300);

/// Inference build of llama.cpp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    Cuda,
    Vulkan,
    Metal,
    Cpu,
}

impl Backend {
    pub fn label(self) -> &'static str {
        match self {
            Backend::Cuda => "cuda",
            Backend::Vulkan => "vulkan",
            Backend::Metal => "metal",
            Backend::Cpu => "cpu",
        }
    }

    fn is_gpu(self) -> bool {
        self != Backend::Cpu
    }

    fn from_label(label: &str) -> Option<Self> {
        [Backend::Cuda, Backend::Vulkan, Backend::Metal, Backend::Cpu]
            .into_iter()
            .find(|backend| backend.label() == label)
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)] // each platform only uses one archive kind
enum Archive {
    Zip,
    TarGz,
}

struct Asset {
    file: &'static str,
    sha256: &'static str,
    archive: Archive,
}

#[allow(dead_code)] // unused on platforms that ship tar.gz archives
const fn zip(file: &'static str, sha256: &'static str) -> Asset {
    Asset {
        file,
        sha256,
        archive: Archive::Zip,
    }
}

#[allow(dead_code)] // unused on platforms that ship zip archives
const fn targz(file: &'static str, sha256: &'static str) -> Asset {
    Asset {
        file,
        sha256,
        archive: Archive::TarGz,
    }
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;

    #[cfg(target_arch = "x86_64")]
    const CUDA: &[Asset] = &[
        zip(
            "llama-b9786-bin-win-cuda-13.3-x64.zip",
            "7367b31cac41e11428dc958a9a71ed4a38bd412be1b24bcbf96ae3f8e2e31857",
        ),
        zip(
            "cudart-llama-bin-win-cuda-13.3-x64.zip",
            "1462a050eb4c684921ba51dcc4cc488a036674c3e73e9945ee705b854808d03e",
        ),
    ];

    #[cfg(target_arch = "x86_64")]
    const VULKAN: &[Asset] = &[zip(
        "llama-b9786-bin-win-vulkan-x64.zip",
        "44bd99d5af6c6b134ea651364a1e16faefbd58bbb3e0f54b4cae852e4f678281",
    )];

    #[cfg(target_arch = "x86_64")]
    const CPU: &[Asset] = &[zip(
        "llama-b9786-bin-win-cpu-x64.zip",
        "5a5587f083604b315f78f3bb1af80b404afa82bb3d9c84cbf174236271a2e909",
    )];

    #[cfg(not(target_arch = "x86_64"))]
    const CPU: &[Asset] = &[zip(
        "llama-b9786-bin-win-cpu-arm64.zip",
        "67c92eea0207ff85cadb68ddc8ad00deb74eb2bef3fe16250348380a31e5c04b",
    )];

    /// NVIDIA first (fastest), then any Vulkan-capable GPU.
    #[cfg(target_arch = "x86_64")]
    pub fn detect() -> Option<Backend> {
        if has_nvidia() {
            Some(Backend::Cuda)
        } else if has_vulkan() {
            Some(Backend::Vulkan)
        } else {
            None
        }
    }

    #[cfg(not(target_arch = "x86_64"))]
    pub fn detect() -> Option<Backend> {
        None
    }

    pub fn assets(backend: Backend) -> Result<&'static [Asset]> {
        match backend {
            Backend::Cpu => Ok(CPU),
            Backend::Vulkan => vulkan_assets(),
            Backend::Cuda => cuda_assets(),
            Backend::Metal => Err(anyhow!("The metal build of llama.cpp is macOS-only")),
        }
    }

    #[cfg(target_arch = "x86_64")]
    fn vulkan_assets() -> Result<&'static [Asset]> {
        Ok(VULKAN)
    }

    #[cfg(not(target_arch = "x86_64"))]
    fn vulkan_assets() -> Result<&'static [Asset]> {
        Err(anyhow!(
            "llama.cpp ships no Vulkan build for Windows on this architecture; set rag.device = \"cpu\""
        ))
    }

    #[cfg(target_arch = "x86_64")]
    fn cuda_assets() -> Result<&'static [Asset]> {
        Ok(CUDA)
    }

    #[cfg(not(target_arch = "x86_64"))]
    fn cuda_assets() -> Result<&'static [Asset]> {
        Err(anyhow!(
            "llama.cpp ships no CUDA build for Windows on this architecture; set rag.device = \"cpu\""
        ))
    }

    fn has_nvidia() -> bool {
        let mut candidates: Vec<PathBuf> = [
            "C:\\Windows\\System32\\nvidia-smi.exe",
            "C:\\Program Files\\NVIDIA Corporation\\NVSMI\\nvidia-smi.exe",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        if let Some(path) = std::env::var_os("PATH") {
            candidates.extend(std::env::split_paths(&path).map(|dir| dir.join("nvidia-smi.exe")));
        }
        candidates.iter().any(|path| path.exists())
    }

    fn has_vulkan() -> bool {
        let system_root = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("C:\\Windows"));
        system_root.join("System32").join("vulkan-1.dll").exists()
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;

    #[cfg(target_arch = "x86_64")]
    const VULKAN: &[Asset] = &[targz(
        "llama-b9786-bin-ubuntu-vulkan-x64.tar.gz",
        "2af42579064ce0107197ffa3e212ac7382956792ecb89976441b9cc109b98c8c",
    )];

    #[cfg(target_arch = "aarch64")]
    const VULKAN: &[Asset] = &[targz(
        "llama-b9786-bin-ubuntu-vulkan-arm64.tar.gz",
        "e6a891d8aaf11675e73e3a46c6c315399c34a632c86a72b2d7f7b259d460b118",
    )];

    #[cfg(target_arch = "x86_64")]
    const CPU: &[Asset] = &[targz(
        "llama-b9786-bin-ubuntu-x64.tar.gz",
        "8acc5f9684dbbb9333d2c5b4daad0eb2ad6cbf26cba1e3b38511359e479469da",
    )];

    #[cfg(target_arch = "aarch64")]
    const CPU: &[Asset] = &[targz(
        "llama-b9786-bin-ubuntu-arm64.tar.gz",
        "ea8377f00c066a86b1d67f46f74295bf1ea6aa4d09fde6a68f4c309bee8b231a",
    )];

    /// llama.cpp publishes no CUDA build for Linux, so a GPU means Vulkan.
    pub fn detect() -> Option<Backend> {
        if has_vulkan() {
            Some(Backend::Vulkan)
        } else {
            None
        }
    }

    pub fn assets(backend: Backend) -> Result<&'static [Asset]> {
        match backend {
            Backend::Cpu => Ok(CPU),
            Backend::Vulkan => Ok(VULKAN),
            Backend::Cuda => Err(anyhow!(
                "llama.cpp publishes no prebuilt CUDA build for Linux; use vulkan or cpu"
            )),
            Backend::Metal => Err(anyhow!("The metal build of llama.cpp is macOS-only")),
        }
    }

    fn has_vulkan() -> bool {
        if (128..136).any(|index| Path::new(&format!("/dev/dri/renderD{index}")).exists()) {
            return true;
        }
        std::fs::read_dir("/usr/share/vulkan/icd.d")
            .map(|entries| entries.filter_map(|entry| entry.ok()).next().is_some())
            .unwrap_or(false)
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    #[cfg(target_arch = "aarch64")]
    const METAL: &[Asset] = &[targz(
        "llama-b9786-bin-macos-arm64.tar.gz",
        "25b6ab406d6a5239d53e0d599136e0a86f102849629edd534590b922c7f7b966",
    )];

    #[cfg(not(target_arch = "aarch64"))]
    const METAL: &[Asset] = &[targz(
        "llama-b9786-bin-macos-x64.tar.gz",
        "1ef445b98b4d83aa3b7633cd583b49d0b87bc995fd38501329c2b8fd25f912a2",
    )];

    /// Every supported Mac has Metal.
    pub fn detect() -> Option<Backend> {
        Some(Backend::Metal)
    }

    pub fn assets(backend: Backend) -> Result<&'static [Asset]> {
        match backend {
            Backend::Cpu | Backend::Metal => Ok(METAL),
            Backend::Cuda => Err(anyhow!(
                "The CUDA build of llama.cpp is not available on macOS"
            )),
            Backend::Vulkan => Err(anyhow!(
                "llama.cpp publishes no prebuilt Vulkan build for macOS; use metal or cpu"
            )),
        }
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux", target_os = "macos")))]
mod platform {
    use super::*;

    pub fn detect() -> Option<Backend> {
        None
    }

    pub fn assets(_backend: Backend) -> Result<&'static [Asset]> {
        Err(anyhow!(
            "The `llama` backend ships prebuilt llama.cpp binaries for Windows, Linux and macOS only"
        ))
    }
}

fn assets(backend: Backend) -> Result<&'static [Asset]> {
    platform::assets(backend)
}

fn detect_gpu() -> Option<Backend> {
    platform::detect()
}

/// Pick the build to run: `rag.device = "cpu"` forces CPU, `"gpu"` requires a
/// detected GPU and `"auto"` (default) uses one when it is available.
pub fn resolve(rag: &RagConfig) -> Result<Backend> {
    match rag.device.to_ascii_lowercase().as_str() {
        "cpu" => Ok(Backend::Cpu),
        "gpu" => detect_gpu().ok_or_else(|| {
            anyhow!(
                "No compatible GPU was detected (rag.device = \"gpu\"). Set rag.device = \"cpu\" or install the GPU driver."
            )
        }),
        "auto" => Ok(detect_gpu().unwrap_or(Backend::Cpu)),
        other => Err(anyhow!(
            "Unsupported rag.device '{}'. Supported: auto, gpu, cpu",
            other
        )),
    }
}

fn server_file() -> &'static str {
    if cfg!(windows) {
        "llama-server.exe"
    } else {
        "llama-server"
    }
}

/// Identifier of the settings a running server was started with.
///
/// A change (device/backend, context size or the model file) means the cached
/// server is stale and must be restarted. It never downloads anything.
pub fn signature(config: &Config) -> Result<String> {
    let backend = resolve(&config.rag)?;
    let model = crate::local::chat_model_dir(config).join("model.gguf");
    let modified = std::fs::metadata(&model)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    Ok(format!(
        "{}|{}|{}|{}",
        backend.label(),
        config.rag.num_ctx,
        model.display(),
        modified
    ))
}

/// Folder that holds the unpacked `llama-server` of one build.
pub fn install_dir(config: &Config, backend: Backend) -> PathBuf {
    root_dir(config).join(format!("{LLAMA_TAG}-{}", backend.label()))
}

/// Folder that holds every downloaded llama.cpp build.
pub fn root_dir(config: &Config) -> PathBuf {
    config.rag_cache_dir().join("llama")
}

/// Labels of the builds that are fully installed on disk.
pub fn installed_builds(config: &Config) -> Vec<&'static str> {
    let mut labels = Vec::new();
    let Ok(entries) = std::fs::read_dir(root_dir(config)) else {
        return labels;
    };
    for entry in entries.filter_map(|entry| entry.ok()) {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(label) = name.strip_prefix(&format!("{LLAMA_TAG}-")) else {
            continue;
        };
        let Some(backend) = Backend::from_label(label) else {
            continue;
        };
        if is_installed(&entry.path()) {
            labels.push(backend.label());
        }
    }
    labels.sort_unstable();
    labels
}

/// Download and unpack the binaries when they are missing (no-op afterwards).
pub async fn ensure_installed(config: &Config) -> Result<PathBuf> {
    let backend = resolve(&config.rag)?;
    ensure_installed_for(config, backend).await
}

/// Marker written after every archive of a build is unpacked.
const INSTALL_MARKER: &str = ".installed";

async fn ensure_installed_for(config: &Config, backend: Backend) -> Result<PathBuf> {
    let assets = assets(backend)?;
    let dir = install_dir(config, backend);
    if is_installed(&dir) {
        return Ok(dir);
    }
    if !config.rag.auto_pull_models {
        return Err(anyhow!(
            "llama.cpp binaries are missing in {}. Run `astro-hd models install` or set rag.auto_pull_models = true.",
            dir.display()
        ));
    }

    eprintln!(
        "Downloading llama.cpp ({}, {})...",
        backend.label(),
        if backend.is_gpu() { "GPU" } else { "CPU" }
    );
    std::fs::create_dir_all(&dir).with_context(|| format!("Failed to create {}", dir.display()))?;
    let _ = std::fs::remove_file(dir.join(INSTALL_MARKER));
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(60 * 60))
        .build()
        .context("Failed to create HTTP client for llama.cpp download")?;

    for asset in assets {
        let archive = dir.join(asset.file);
        download(&client, asset, &archive).await?;
        let target = dir.clone();
        let source = archive.clone();
        let kind = asset.archive;
        tokio::task::spawn_blocking(move || extract(&source, &target, kind))
            .await
            .context("llama.cpp extraction task failed")??;
        let _ = std::fs::remove_file(&archive);
    }

    let server = dir.join(server_file());
    if !server.exists() {
        return Err(anyhow!(
            "Archive did not contain {} in {}",
            server_file(),
            dir.display()
        ));
    }
    make_executable(&server)?;
    std::fs::write(dir.join(INSTALL_MARKER), backend.label())
        .with_context(|| format!("Failed to write the install marker in {}", dir.display()))?;
    eprintln!(
        "llama.cpp ready: {} ({})",
        server.display(),
        backend.label()
    );
    Ok(dir)
}

fn is_installed(dir: &Path) -> bool {
    dir.join(INSTALL_MARKER).exists() && dir.join(server_file()).exists()
}

/// Running `llama-server` process; killed when the value is dropped.
pub struct LlamaServer {
    child: Child,
    port: u16,
    backend: Backend,
}

impl LlamaServer {
    /// OpenAI-compatible base URL of this instance.
    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/v1", self.port)
    }

    pub fn backend(&self) -> Backend {
        self.backend
    }

    /// TCP port this instance listens on.
    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for LlamaServer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Start `llama-server`; falls back to the CPU build when the GPU one fails and
/// the device was chosen automatically.
pub async fn start(config: &Config) -> Result<LlamaServer> {
    let backend = resolve(&config.rag)?;
    match start_with(config, backend).await {
        Ok(server) => Ok(server),
        Err(error) if backend.is_gpu() && config.rag.device.eq_ignore_ascii_case("auto") => {
            eprintln!(
                "llama.cpp with {} failed: {}. Falling back to the CPU build...",
                backend.label(),
                error
            );
            start_with(config, Backend::Cpu)
                .await
                .with_context(|| format!("llama.cpp failed on both {} and cpu", backend.label()))
        }
        Err(error) => Err(error),
    }
}

async fn start_with(config: &Config, backend: Backend) -> Result<LlamaServer> {
    let dir = ensure_installed_for(config, backend).await?;
    let model_dir = crate::local::ensure_chat_model(config).await?;
    let model = model_dir.join("model.gguf");
    let port = free_port()?;
    let device = pick_device(&dir.join(server_file()));

    let log_path = dir.join("server.log");
    let log = std::fs::File::create(&log_path)
        .with_context(|| format!("Failed to create {}", log_path.display()))?;

    let mut command = Command::new(dir.join(server_file()));
    command
        .arg("--model")
        .arg(&model)
        .arg("--host")
        .arg("127.0.0.1")
        .arg("--port")
        .arg(port.to_string())
        .arg("--ctx-size")
        .arg(config.rag.num_ctx.to_string())
        .arg("--n-gpu-layers")
        .arg("99")
        // One slot keeps the whole KV cache on the GPU.
        .arg("--parallel")
        .arg("1")
        .arg("--jinja")
        .current_dir(&dir)
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log));
    if let Some(device) = &device {
        command.arg("--device").arg(device);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Keep the console window of the child process hidden.
        command.creation_flags(0x0800_0000);
    }

    eprintln!(
        "Starting llama.cpp ({}) on 127.0.0.1:{port}{}...",
        backend.label(),
        device
            .as_deref()
            .map(|device| format!(", device {device}"))
            .unwrap_or_default()
    );
    let child = command
        .spawn()
        .with_context(|| format!("Failed to start {}", server_file()))?;
    let mut server = LlamaServer {
        child,
        port,
        backend,
    };
    wait_until_ready(&mut server, &log_path).await?;
    Ok(server)
}

async fn wait_until_ready(server: &mut LlamaServer, log: &Path) -> Result<()> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .context("Failed to create health-check client")?;
    let url = format!("http://127.0.0.1:{}/health", server.port);
    let deadline = Instant::now() + STARTUP_TIMEOUT;

    loop {
        if let Some(status) = server
            .child
            .try_wait()
            .context("Failed to poll llama.cpp")?
        {
            return Err(anyhow!(
                "llama.cpp exited with {status} during startup. Log {}:\n{}",
                log.display(),
                log_tail(log)
            ));
        }
        if let Ok(response) = client.get(&url).send().await {
            if response.status().is_success() {
                return Ok(());
            }
        }
        if Instant::now() > deadline {
            return Err(anyhow!(
                "llama.cpp did not become ready in {}s. Log {}:\n{}",
                STARTUP_TIMEOUT.as_secs(),
                log.display(),
                log_tail(log)
            ));
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}

fn log_tail(path: &Path) -> String {
    const TAIL: usize = 2000;
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let start = text
        .char_indices()
        .rev()
        .nth(TAIL)
        .map(|(offset, _)| offset)
        .unwrap_or(0);
    text[start..].trim().to_string()
}

fn free_port() -> Result<u16> {
    let listener =
        std::net::TcpListener::bind("127.0.0.1:0").context("Failed to reserve a local port")?;
    let port = listener
        .local_addr()
        .context("Failed to read the reserved port")?
        .port();
    drop(listener);
    Ok(port)
}

/// Pick the discrete GPU when several devices are visible.
///
/// Integrated GPUs are frequently listed first, and llama.cpp would offload the
/// model to them, which is several times slower than a dedicated card.
fn pick_device(exe: &Path) -> Option<String> {
    let output = Command::new(exe).arg("--list-devices").output().ok()?;
    let mut listing = String::from_utf8_lossy(&output.stdout).to_string();
    listing.push_str(&String::from_utf8_lossy(&output.stderr));
    parse_device(&listing)
}

/// Parse `llama-server --list-devices` output and pick the best device id.
fn parse_device(listing: &str) -> Option<String> {
    let mut best: Option<(bool, u64, String)> = None;
    for line in listing.lines() {
        let Some((id, description)) = line.trim().split_once(':') else {
            continue;
        };
        let id = id.trim();
        let description = description.trim();
        // Skip the "Available devices:" header and the CPU pseudo-device.
        if id.is_empty()
            || id.contains(char::is_whitespace)
            || description.is_empty()
            || id.eq_ignore_ascii_case("CPU")
        {
            continue;
        }
        let candidate = (
            is_discrete(description),
            free_mib(description).unwrap_or(0),
            id.to_string(),
        );
        if best
            .as_ref()
            .is_none_or(|current| (candidate.0, candidate.1) > (current.0, current.1))
        {
            best = Some(candidate);
        }
    }
    best.map(|(_, _, id)| id)
}

fn is_discrete(description: &str) -> bool {
    let description = description.to_ascii_lowercase();
    [
        "nvidia",
        "geforce",
        "rtx",
        "quadro",
        "radeon rx",
        "tesla",
        "arc a",
    ]
    .iter()
    .any(|marker| description.contains(marker))
}

fn free_mib(description: &str) -> Option<u64> {
    description
        .rsplit('(')
        .next()?
        .split(',')
        .nth(1)?
        .split(')')
        .next()?
        .trim()
        .strip_suffix("MiB free")?
        .trim()
        .parse()
        .ok()
}

async fn download(client: &reqwest::Client, asset: &Asset, target: &Path) -> Result<()> {
    let url = format!("{DOWNLOAD_ROOT}/{LLAMA_TAG}/{}", asset.file);
    let mut response = client
        .get(&url)
        .send()
        .await
        .with_context(|| format!("Failed to download {url}"))?
        .error_for_status()
        .with_context(|| format!("Download rejected for {url}"))?;

    let total = response.content_length().unwrap_or(0);
    let mut hasher = Sha256::new();
    let mut file = std::fs::File::create(target)
        .with_context(|| format!("Failed to create {}", target.display()))?;
    let mut downloaded = 0u64;
    let mut next_report = 32 * 1024 * 1024;

    while let Some(chunk) = response
        .chunk()
        .await
        .with_context(|| format!("Download of {} was interrupted", asset.file))?
    {
        hasher.update(&chunk);
        file.write_all(&chunk)
            .with_context(|| format!("Failed to write {}", target.display()))?;
        downloaded += chunk.len() as u64;
        if downloaded >= next_report {
            let total_note = if total > 0 {
                format!("/{:.0}", total as f64 / (1024.0 * 1024.0))
            } else {
                String::new()
            };
            eprintln!(
                "  {:.0}{} MB",
                downloaded as f64 / (1024.0 * 1024.0),
                total_note
            );
            next_report += 32 * 1024 * 1024;
        }
    }
    file.flush().ok();
    drop(file);

    if total > 0 && downloaded != total {
        let _ = std::fs::remove_file(target);
        return Err(anyhow!(
            "{}: expected {} bytes, got {}. Re-run to retry.",
            asset.file,
            total,
            downloaded
        ));
    }

    let digest = format!("{:x}", hasher.finalize());
    if digest != asset.sha256 {
        let _ = std::fs::remove_file(target);
        return Err(anyhow!(
            "{}: checksum mismatch (expected {}, got {})",
            asset.file,
            asset.sha256,
            digest
        ));
    }
    Ok(())
}

fn extract(archive_path: &Path, dir: &Path, kind: Archive) -> Result<()> {
    match kind {
        Archive::Zip => {
            let file = std::fs::File::open(archive_path)
                .with_context(|| format!("Failed to open {}", archive_path.display()))?;
            let mut archive = zip::ZipArchive::new(file)
                .with_context(|| format!("Failed to read {}", archive_path.display()))?;
            archive
                .extract(dir)
                .with_context(|| format!("Failed to extract into {}", dir.display()))
        }
        Archive::TarGz => {
            let file = std::fs::File::open(archive_path)
                .with_context(|| format!("Failed to open {}", archive_path.display()))?;
            let decoder = flate2::read::GzDecoder::new(file);
            let mut archive = tar::Archive::new(decoder);
            archive
                .unpack(dir)
                .with_context(|| format!("Failed to extract into {}", dir.display()))
        }
    }
}

#[cfg(unix)]
fn make_executable(path: &Path) -> Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut permissions = std::fs::metadata(path)
        .with_context(|| format!("Failed to read {}", path.display()))?
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(path, permissions)
        .with_context(|| format!("Failed to chmod {}", path.display()))
}

#[cfg(not(unix))]
fn make_executable(_path: &Path) -> Result<()> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_build_is_available_everywhere() {
        assert!(assets(Backend::Cpu).is_ok());
    }

    #[test]
    fn install_folder_depends_on_the_build() {
        let config = Config::default();
        let dir = install_dir(&config, Backend::Cpu);
        assert!(dir.starts_with(config.rag_cache_dir()));
        assert!(dir.ends_with(format!("{LLAMA_TAG}-cpu")));
    }

    #[test]
    fn device_listing_is_parsed() {
        let line = "NVIDIA GeForce RTX 3070 Laptop GPU (8018 MiB, 7250 MiB free)";
        assert_eq!(free_mib(line), Some(7250));
        assert!(is_discrete(line));
        assert_eq!(
            free_mib("AMD Radeon(TM) Graphics (16305 MiB, 15489 MiB free)"),
            Some(15489)
        );
        assert!(!is_discrete("AMD Radeon(TM) Graphics"));
        assert_eq!(free_mib("CPU"), None);
    }

    #[test]
    fn best_device_is_picked_from_the_listing() {
        let listing = "Available devices:\n  CPU     : AMD Ryzen 7 5800H (32098 MiB, 12141 MiB free)\n  Vulkan0 : AMD Radeon(TM) Graphics (16305 MiB, 15489 MiB free)\n  Vulkan1 : NVIDIA GeForce RTX 3070 Laptop GPU (8018 MiB, 7250 MiB free)\n";
        assert_eq!(parse_device(listing).as_deref(), Some("Vulkan1"));

        // A partially initialised backend prints the header only.
        assert_eq!(parse_device("Available devices:\n"), None);
        assert_eq!(parse_device(""), None);
    }

    #[test]
    fn device_setting_is_validated() {
        let cpu = RagConfig {
            device: "cpu".to_string(),
            ..RagConfig::default()
        };
        assert_eq!(resolve(&cpu).unwrap(), Backend::Cpu);

        // `gpu` only resolves when a compatible device exists.
        let gpu = RagConfig {
            device: "gpu".to_string(),
            ..RagConfig::default()
        };
        assert_eq!(resolve(&gpu).is_ok(), detect_gpu().is_some());

        let unknown = RagConfig {
            device: "nonsense".to_string(),
            ..RagConfig::default()
        };
        assert!(resolve(&unknown).is_err());
    }
}
