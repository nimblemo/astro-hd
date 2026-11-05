//! Background runtime that owns the long-lived inference services.
//!
//! The CLI itself is short-lived and cannot keep `llama-server` warm between
//! calls, so the first call that needs a service starts a detached "runtime"
//! process — the same binary running the hidden `__runtime` command. Every
//! subsequent CLI call extends the runtime lease; once no call arrives within
//! `rag.keep_alive_secs`, the runtime stops its services and exits.
//!
//! The CLI talks to the runtime over a JSON-lines protocol on a localhost TCP
//! port recorded in `runtime.json` inside the RAG cache folder. All requests are
//! stateless one-shot round trips, so a missing or crashed runtime is detected
//! by a failed connection and simply replaced.
use crate::config::Config;
use crate::llama;
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream as AsyncTcpStream};
use tokio::sync::{Mutex, Notify};

const STATE_FILE: &str = "runtime.json";
const LOCK_FILE: &str = "runtime.lock";
const LOG_FILE: &str = "runtime.log";

/// Round-trip timeout of the cheap control requests (`extend`, `status`, `stop`).
const CONTROL_TIMEOUT: Duration = Duration::from_secs(5);
/// How long to wait for a freshly spawned runtime to answer.
const SPAWN_TIMEOUT: Duration = Duration::from_secs(30);
/// `llama` may need to load the model into memory on its first call.
const LLAMA_TIMEOUT: Duration = Duration::from_secs(60 * 30);
/// A lock file older than this belongs to a runtime that never came up.
const LOCK_STALE: Duration = Duration::from_secs(30);

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

/// One control request, serialized as `{"op": "...", ...}`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
enum Request {
    /// Extend the lease by `ttl` seconds.
    Extend { ttl: u64 },
    /// Make sure `llama-server` runs and return its address.
    Llama,
    /// Report the runtime and service state.
    Status,
    /// Stop every service and exit.
    Stop,
}

/// Snapshot returned by the `status` request and shown by `models status`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Status {
    pub pid: u32,
    pub uptime_secs: u64,
    pub keep_alive_secs: u64,
    pub expires_in_secs: u64,
    pub llama_port: Option<u16>,
    pub llama_backend: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Reply {
    ok: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    backend: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    status: Option<Status>,
}

impl Reply {
    fn ok() -> Self {
        Self {
            ok: true,
            ..Self::default()
        }
    }

    fn error(message: impl Into<String>) -> Self {
        Self {
            ok: false,
            error: Some(message.into()),
            ..Self::default()
        }
    }
}

/// On-disk handle that lets a new CLI process reach a running runtime.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct StateFile {
    pid: u32,
    port: u16,
    started_ms: u64,
    /// Binary version; a mismatch after an upgrade makes the runtime stale.
    version: String,
}

fn state_path(config: &Config) -> PathBuf {
    config.rag_cache_dir().join(STATE_FILE)
}

fn lock_path(config: &Config) -> PathBuf {
    config.rag_cache_dir().join(LOCK_FILE)
}

fn read_state(config: &Config) -> Option<StateFile> {
    let content = std::fs::read_to_string(state_path(config)).ok()?;
    let state: StateFile = serde_json::from_str(&content).ok()?;
    if state.version != env!("CARGO_PKG_VERSION") {
        return None;
    }
    Some(state)
}

fn write_state(config: &Config, state: &StateFile) -> Result<()> {
    let path = state_path(config);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create {}", parent.display()))?;
    }
    let temporary = path.with_extension("tmp");
    std::fs::write(&temporary, serde_json::to_string(state)?)
        .with_context(|| format!("Failed to write {}", temporary.display()))?;
    // `rename` does not replace an existing file on Windows.
    let _ = std::fs::remove_file(&path);
    std::fs::rename(&temporary, &path)
        .with_context(|| format!("Failed to install {}", path.display()))
}

/// Send one request to the runtime; returns `None` when it is unreachable.
fn send(config: &Config, request: &Request, timeout: Duration) -> Option<Reply> {
    let state = read_state(config)?;
    let address = SocketAddr::from(([127, 0, 0, 1], state.port));
    let stream = TcpStream::connect_timeout(&address, Duration::from_millis(700)).ok()?;
    stream.set_write_timeout(Some(CONTROL_TIMEOUT)).ok()?;
    stream.set_read_timeout(Some(timeout)).ok()?;

    let mut writer = stream.try_clone().ok()?;
    let mut line = serde_json::to_string(request).ok()?;
    line.push('\n');
    writer.write_all(line.as_bytes()).ok()?;
    writer.flush().ok()?;

    let mut response = String::new();
    BufReader::new(stream).read_line(&mut response).ok()?;
    serde_json::from_str(response.trim()).ok()
}

/// A live runtime that answered the probe, cleaned up otherwise.
fn live_state(config: &Config) -> Option<StateFile> {
    let state = read_state(config)?;
    match send(
        config,
        &Request::Extend {
            ttl: config.rag.keep_alive_secs,
        },
        Duration::from_secs(2),
    ) {
        Some(reply) if reply.ok => Some(state),
        _ => {
            let _ = std::fs::remove_file(state_path(config));
            None
        }
    }
}

/// Extend the lease of a running runtime. No-op when it is not running, so
/// plain chart calculations never spawn a background process.
pub fn touch(config: &Config) {
    if config.rag.keep_alive_secs == 0 {
        return;
    }
    let _ = send(
        config,
        &Request::Extend {
            ttl: config.rag.keep_alive_secs,
        },
        Duration::from_secs(2),
    );
}

/// Current runtime state, or `None` when it is not running.
pub fn status(config: &Config) -> Option<Status> {
    send(config, &Request::Status, CONTROL_TIMEOUT)?.status
}

/// Ask the runtime to stop; returns whether a running runtime was stopped.
pub fn stop(config: &Config) -> bool {
    match send(config, &Request::Stop, CONTROL_TIMEOUT) {
        Some(reply) => reply.ok,
        None => {
            let _ = std::fs::remove_file(state_path(config));
            false
        }
    }
}

/// Handle of the llama.cpp server used by one `ask` call.
///
/// Either a server owned by the background runtime (reused across calls) or a
/// one-shot server started in this process and stopped on drop.
pub struct LlamaEndpoint {
    base_url: String,
    backend: String,
    /// Set only in the fallback path; dropping it stops the local server.
    _local: Option<llama::LlamaServer>,
}

impl LlamaEndpoint {
    /// OpenAI-compatible base URL.
    pub fn base_url(&self) -> String {
        self.base_url.clone()
    }

    /// Human-readable backend label (`cuda`, `vulkan`, `metal`, `cpu`).
    pub fn backend(&self) -> String {
        self.backend.clone()
    }
}

/// Return a ready llama.cpp server, reusing the background runtime when possible.
///
/// Binaries and weights are installed here (with progress in this terminal), so
/// the runtime only has to start the process.
pub async fn llama_endpoint(config: &Config) -> Result<LlamaEndpoint> {
    llama::ensure_installed(config).await?;
    crate::local::ensure_chat_model(config).await?;

    if config.rag.keep_alive_secs > 0 {
        let owned = config.clone();
        let managed = tokio::task::spawn_blocking(move || managed_endpoint(&owned))
            .await
            .unwrap_or_else(|error| Err(anyhow!("Runtime task failed: {error}")));
        match managed {
            Ok(endpoint) => return Ok(endpoint),
            Err(error) => eprintln!(
                "Background runtime unavailable ({}). Falling back to a one-shot llama.cpp server.",
                error
            ),
        }
    }

    let server = llama::start(config).await?;
    Ok(LlamaEndpoint {
        base_url: server.base_url(),
        backend: server.backend().label().to_string(),
        _local: Some(server),
    })
}

fn managed_endpoint(config: &Config) -> Result<LlamaEndpoint> {
    ensure_running(config)?;
    let reply = send(config, &Request::Llama, LLAMA_TIMEOUT)
        .ok_or_else(|| anyhow!("The background runtime did not answer"))?;
    if !reply.ok {
        return Err(anyhow!(reply
            .error
            .unwrap_or_else(|| "llama.cpp failed to start".to_string())));
    }
    Ok(LlamaEndpoint {
        base_url: reply
            .url
            .ok_or_else(|| anyhow!("The runtime returned no llama.cpp address"))?,
        backend: reply.backend.unwrap_or_else(|| "cpu".to_string()),
        _local: None,
    })
}

/// Connect to a running runtime or start a new one.
fn ensure_running(config: &Config) -> Result<StateFile> {
    if let Some(state) = live_state(config) {
        return Ok(state);
    }
    if create_lock(config)? {
        let _ = std::fs::remove_file(state_path(config));
        let result = spawn_daemon(config).and_then(|()| wait_for_state(config));
        let _ = std::fs::remove_file(lock_path(config));
        result
    } else {
        // Another process is starting it; wait for the shared instance.
        wait_for_state(config)
    }
}

/// Create the spawn lock; `false` when another process holds a fresh lock.
fn create_lock(config: &Config) -> Result<bool> {
    let path = lock_path(config);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create {}", parent.display()))?;
    }
    for attempt in 0..2 {
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                let _ = write!(file, "{}", std::process::id());
                return Ok(true);
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                let stale = std::fs::metadata(&path)
                    .and_then(|metadata| metadata.modified())
                    .ok()
                    .and_then(|modified| modified.elapsed().ok())
                    .map(|age| age > LOCK_STALE)
                    .unwrap_or(false);
                // A crashed spawner leaves the lock behind; steal it once.
                if stale && attempt == 0 {
                    let _ = std::fs::remove_file(&path);
                    continue;
                }
                return Ok(false);
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(false)
}

/// Spawn the detached runtime process.
fn spawn_daemon(config: &Config) -> Result<()> {
    let exe = std::env::current_exe().context("Failed to locate the astro-hd binary")?;
    let log_path = config.rag_cache_dir().join(LOG_FILE);
    if let Some(parent) = log_path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("Failed to create {}", parent.display()))?;
    }
    let log = std::fs::File::create(&log_path)
        .with_context(|| format!("Failed to create {}", log_path.display()))?;

    let mut command = Command::new(exe);
    command
        .arg("__runtime")
        .arg("--keep-alive")
        .arg(config.rag.keep_alive_secs.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone()?))
        .stderr(Stdio::from(log));
    if let Ok(cwd) = std::env::current_dir() {
        command.current_dir(cwd);
    }

    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // New session so the runtime survives the closing terminal (SIGHUP).
        unsafe {
            command.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW);
    }

    command
        .spawn()
        .context("Failed to start the background runtime")?;
    Ok(())
}

/// Poll until a runtime answers or the spawn deadline passes.
fn wait_for_state(config: &Config) -> Result<StateFile> {
    let deadline = Instant::now() + SPAWN_TIMEOUT;
    loop {
        if let Some(state) = live_state(config) {
            return Ok(state);
        }
        if Instant::now() > deadline {
            return Err(anyhow!(
                "The background runtime did not start in {}s. See {}",
                SPAWN_TIMEOUT.as_secs(),
                config.rag_cache_dir().join(LOG_FILE).display()
            ));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Long-lived services owned by the runtime.
#[derive(Default)]
struct Services {
    llama: Option<llama::LlamaServer>,
    /// Signature of the settings `llama` was started with.
    signature: String,
}

/// Shared runtime state, accessed from the accept loop and the handlers.
struct Runtime {
    config: Config,
    started_ms: u64,
    /// Idle timeout currently in effect; replaced by every `extend`.
    ttl_secs: AtomicU64,
    /// Unix millis at which the runtime stops; refreshed by `extend`.
    deadline_ms: AtomicU64,
    services: Mutex<Services>,
    shutdown: Notify,
}

/// Entry point of the hidden `__runtime` command.
pub fn run_daemon(keep_alive_secs: u64) -> Result<()> {
    crate::rag::runtime()?.block_on(daemon(keep_alive_secs))
}

async fn daemon(keep_alive_secs: u64) -> Result<()> {
    let config = Config::load();
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .context("Failed to bind the runtime control port")?;
    let port = listener
        .local_addr()
        .context("Failed to read the runtime control port")?
        .port();

    let started_ms = now_ms();
    write_state(
        &config,
        &StateFile {
            pid: std::process::id(),
            port,
            started_ms,
            version: env!("CARGO_PKG_VERSION").to_string(),
        },
    )?;

    let context = Arc::new(Runtime {
        config,
        started_ms,
        ttl_secs: AtomicU64::new(keep_alive_secs),
        deadline_ms: AtomicU64::new(started_ms + keep_alive_secs * 1000),
        services: Mutex::new(Services::default()),
        shutdown: Notify::new(),
    });

    loop {
        let remaining = context
            .deadline_ms
            .load(Ordering::Relaxed)
            .saturating_sub(now_ms());
        tokio::select! {
            accepted = listener.accept() => {
                if let Ok((stream, _)) = accepted {
                    let context = context.clone();
                    tokio::spawn(async move { handle_connection(stream, context).await });
                }
            }
            _ = tokio::time::sleep(Duration::from_millis(remaining)) => {
                if now_ms() >= context.deadline_ms.load(Ordering::Relaxed) {
                    break;
                }
            }
            _ = context.shutdown.notified() => break,
        }
    }

    // Stop every service: dropping the server kills its process.
    let _ = context.services.lock().await.llama.take();
    let _ = std::fs::remove_file(state_path(&context.config));
    let _ = std::fs::remove_file(lock_path(&context.config));
    Ok(())
}

async fn handle_connection(stream: AsyncTcpStream, context: Arc<Runtime>) {
    let (read_half, mut write_half) = stream.into_split();
    let mut reader = tokio::io::BufReader::new(read_half);
    let mut line = String::new();
    if !matches!(
        tokio::time::timeout(CONTROL_TIMEOUT, reader.read_line(&mut line)).await,
        Ok(Ok(_))
    ) {
        return;
    }

    let request = match serde_json::from_str::<Request>(line.trim()) {
        Ok(request) => request,
        Err(error) => {
            let _ = write_reply(
                &mut write_half,
                &Reply::error(format!("Bad request: {error}")),
            )
            .await;
            return;
        }
    };

    let (reply, stop) = match request {
        Request::Extend { ttl } => {
            context.ttl_secs.store(ttl, Ordering::Relaxed);
            context
                .deadline_ms
                .store(now_ms() + ttl * 1000, Ordering::Relaxed);
            (Reply::ok(), false)
        }
        Request::Llama => (ensure_llama(&context).await, false),
        Request::Status => (status_reply(&context).await, false),
        Request::Stop => (Reply::ok(), true),
    };

    let _ = write_reply(&mut write_half, &reply).await;
    if stop {
        context.shutdown.notify_one();
    }
}

async fn write_reply<W: AsyncWriteExt + Unpin>(
    writer: &mut W,
    reply: &Reply,
) -> std::io::Result<()> {
    let mut line = serde_json::to_string(reply).unwrap_or_else(|_| "{\"ok\":false}".to_string());
    line.push('\n');
    writer.write_all(line.as_bytes()).await?;
    writer.flush().await
}

async fn ensure_llama(context: &Runtime) -> Reply {
    let mut services = context.services.lock().await;
    let signature = match llama::signature(&context.config) {
        Ok(signature) => signature,
        Err(error) => return Reply::error(error.to_string()),
    };

    if let Some(server) = services.llama.as_ref() {
        if services.signature == signature {
            return Reply {
                ok: true,
                url: Some(server.base_url()),
                backend: Some(server.backend().label().to_string()),
                ..Reply::default()
            };
        }
        // Settings changed: stop the outdated server before starting a new one.
        services.llama = None;
    }

    match llama::start(&context.config).await {
        Ok(server) => {
            let reply = Reply {
                ok: true,
                url: Some(server.base_url()),
                backend: Some(server.backend().label().to_string()),
                ..Reply::default()
            };
            services.signature = signature;
            services.llama = Some(server);
            reply
        }
        Err(error) => Reply::error(format!("{error:#}")),
    }
}

async fn status_reply(context: &Runtime) -> Reply {
    let services = context.services.lock().await;
    let (llama_port, llama_backend) = match &services.llama {
        Some(server) => (
            Some(server.port()),
            Some(server.backend().label().to_string()),
        ),
        None => (None, None),
    };
    let now = now_ms();
    let deadline = context.deadline_ms.load(Ordering::Relaxed);

    Reply {
        ok: true,
        status: Some(Status {
            pid: std::process::id(),
            uptime_secs: now.saturating_sub(context.started_ms) / 1000,
            keep_alive_secs: context.ttl_secs.load(Ordering::Relaxed),
            expires_in_secs: deadline.saturating_sub(now) / 1000,
            llama_port,
            llama_backend,
        }),
        ..Reply::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_round_trip_through_the_protocol() {
        for request in [
            Request::Extend { ttl: 42 },
            Request::Llama,
            Request::Status,
            Request::Stop,
        ] {
            let encoded = serde_json::to_string(&request).unwrap();
            let decoded: Request = serde_json::from_str(&encoded).unwrap();
            assert_eq!(format!("{request:?}"), format!("{decoded:?}"));
        }
        assert_eq!(
            serde_json::to_string(&Request::Llama).unwrap(),
            "{\"op\":\"llama\"}"
        );
    }

    #[test]
    fn reply_keeps_only_set_fields() {
        let encoded = serde_json::to_string(&Reply::error("boom")).unwrap();
        assert!(encoded.contains("\"ok\":false"));
        assert!(encoded.contains("\"error\":\"boom\""));
        assert!(!encoded.contains("url"));
    }

    #[test]
    fn state_file_lives_in_the_rag_cache() {
        let config = Config::default();
        assert!(state_path(&config).starts_with(config.rag_cache_dir()));
        assert!(lock_path(&config).starts_with(config.rag_cache_dir()));
        assert_ne!(state_path(&config), lock_path(&config));
    }
}
