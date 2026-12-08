use crate::control::protocol::{ControlRequest, ControlResponse, VisibilityAction};
use crate::host_env::{host_command, is_path_inside_current_appdir};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub const ENV_CONTROL_ENDPOINT: &str = "FROSTED_CONTROL_ENDPOINT";
pub const MAX_FRAME_BYTES: usize = 64 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(5);
const AUTO_LAUNCH_TIMEOUT: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    NotRunning(String),
    InvalidResponse(String),
    Timeout(String),
    Io(String),
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRunning(m)
            | Self::InvalidResponse(m)
            | Self::Timeout(m)
            | Self::Io(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for TransportError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlEndpoint {
    path: PathBuf,
    is_custom: bool,
}

impl ControlEndpoint {
    pub fn from_path(path: PathBuf) -> Self {
        Self {
            path,
            is_custom: true,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn resolve() -> Self {
        if let Some(custom) = std::env::var_os(ENV_CONTROL_ENDPOINT) {
            if !custom.is_empty() {
                return Self::from_path(PathBuf::from(custom));
            }
        }
        Self {
            path: default_endpoint_path(),
            is_custom: false,
        }
    }
}

#[cfg(unix)]
fn current_effective_uid() -> u32 {
    extern "C" {
        fn geteuid() -> u32;
    }
    // SAFETY: POSIX `geteuid()` is always safe and thread-safe to invoke.
    unsafe { geteuid() }
}

#[cfg(unix)]
fn default_endpoint_path() -> PathBuf {
    #[cfg(target_os = "linux")]
    if let Some(runtime_dir) = std::env::var_os("XDG_RUNTIME_DIR") {
        if !runtime_dir.is_empty() {
            return PathBuf::from(runtime_dir)
                .join("frosted")
                .join("control.sock");
        }
    }

    let uid = current_effective_uid();
    if let Some(tmp) = std::env::var_os("TMPDIR") {
        if !tmp.is_empty() {
            return PathBuf::from(tmp)
                .join(format!("frosted-{uid}"))
                .join("control.sock");
        }
    }
    PathBuf::from("/tmp")
        .join(format!("frosted-{uid}"))
        .join("control.sock")
}

#[cfg(windows)]
fn default_endpoint_path() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        if !local.is_empty() {
            return PathBuf::from(local)
                .join("io.github.jovijovi.frosted")
                .join("control.json");
        }
    }
    std::env::temp_dir()
        .join("io.github.jovijovi.frosted")
        .join("control.json")
}

#[derive(Debug, Serialize, Deserialize)]
struct WireRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    token: Option<String>,
    request: ControlRequest,
}

fn read_bounded_line<R: Read>(reader: R, max_bytes: usize) -> io::Result<String> {
    let mut limited = BufReader::new(reader).take((max_bytes + 1) as u64);
    let mut line = String::new();
    let n = limited.read_line(&mut line)?;
    if n == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "connection closed before frame completed",
        ));
    }
    if line.len() > max_bytes {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("control frame exceeds {max_bytes} byte limit"),
        ));
    }
    Ok(line)
}

fn write_json_line<W: Write, T: Serialize>(mut writer: W, value: &T) -> io::Result<()> {
    let mut payload = serde_json::to_string(value)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    payload.push('\n');
    writer.write_all(payload.as_bytes())?;
    writer.flush()
}

fn send_framed_stream<S: Read + Write>(
    mut stream: S,
    token: Option<String>,
    request: &ControlRequest,
) -> Result<ControlResponse, TransportError> {
    let wire = WireRequest {
        token,
        request: request.clone(),
    };
    write_json_line(&mut stream, &wire)
        .map_err(|e| TransportError::Io(format!("failed to send control request: {e}")))?;

    let line = read_bounded_line(&mut stream, MAX_FRAME_BYTES).map_err(|e| match e.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => {
            TransportError::Timeout("timed out waiting for Frosted response".to_string())
        }
        _ => TransportError::Io(format!("failed to read control response: {e}")),
    })?;

    serde_json::from_str::<ControlResponse>(line.trim())
        .map_err(|e| TransportError::InvalidResponse(format!("invalid response JSON: {e}")))
}

fn handle_framed_stream<S, F>(mut stream: S, expected_token: Option<&str>, handler: &F)
where
    S: Read + Write,
    F: Fn(ControlRequest) -> ControlResponse,
{
    let response = match read_bounded_line(&mut stream, MAX_FRAME_BYTES) {
        Ok(line) => match serde_json::from_str::<WireRequest>(line.trim()) {
            Ok(wire) => {
                let auth_ok = match expected_token {
                    Some(expected) => wire
                        .token
                        .as_deref()
                        .map(|actual| constant_time_eq(actual.as_bytes(), expected.as_bytes()))
                        .unwrap_or(false),
                    None => true,
                };
                if auth_ok {
                    handler(wire.request)
                } else {
                    ControlResponse::err("unauthorized", "invalid local control token")
                }
            }
            Err(err) => {
                ControlResponse::err("invalid_request", format!("malformed control request: {err}"))
            }
        },
        Err(err) => {
            let code = if err.kind() == io::ErrorKind::InvalidData {
                "frame_too_large"
            } else {
                "io_error"
            };
            ControlResponse::err(code, err.to_string())
        }
    };

    let _ = write_json_line(&mut stream, &response);
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn spawn_request_worker<S, F>(stream: S, expected_token: Option<Arc<String>>, handler: Arc<F>)
where
    S: Read + Write + Send + 'static,
    F: Fn(ControlRequest) -> ControlResponse + Send + Sync + 'static,
{
    let _ = thread::Builder::new()
        .name("frosted-ctl-req".into())
        .spawn(move || {
            handle_framed_stream(
                stream,
                expected_token.as_deref().map(String::as_str),
                handler.as_ref(),
            );
        });
}

pub struct ControlServerGuard {
    shutdown: Arc<AtomicBool>,
    endpoint: ControlEndpoint,
    #[cfg(windows)]
    port: u16,
    join_handle: Option<JoinHandle<()>>,
}

impl Drop for ControlServerGuard {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        #[cfg(unix)]
        {
            let _ = std::os::unix::net::UnixStream::connect(self.endpoint.path());
        }
        #[cfg(windows)]
        {
            let _ = std::net::TcpStream::connect(("127.0.0.1", self.port));
        }
        if let Some(handle) = self.join_handle.take() {
            let _ = handle.join();
        }
        let _ = fs::remove_file(self.endpoint.path());
    }
}

pub struct ControlServer;

impl ControlServer {
    pub fn start<F>(
        endpoint: ControlEndpoint,
        handler: F,
    ) -> Result<ControlServerGuard, TransportError>
    where
        F: Fn(ControlRequest) -> ControlResponse + Send + Sync + 'static,
    {
        #[cfg(unix)]
        {
            start_unix_server(endpoint, Arc::new(handler))
        }
        #[cfg(windows)]
        {
            start_windows_server(endpoint, Arc::new(handler))
        }
    }
}

#[cfg(unix)]
fn prepare_unix_socket_parent(parent: &Path, is_custom: bool) -> Result<(), TransportError> {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    if is_custom {
        fs::create_dir_all(parent)
            .map_err(|e| TransportError::Io(format!("failed to create socket dir: {e}")))?;
        return Ok(());
    }

    fs::create_dir_all(parent)
        .map_err(|e| TransportError::Io(format!("failed to create socket dir: {e}")))?;
    let meta = fs::symlink_metadata(parent)
        .map_err(|e| TransportError::Io(format!("failed to stat socket dir: {e}")))?;
    if meta.file_type().is_symlink() || !meta.is_dir() {
        return Err(TransportError::Io(format!(
            "refusing to use non-directory or symlink socket dir: {}",
            parent.display()
        )));
    }
    let expected_uid = current_effective_uid();
    if meta.uid() != expected_uid {
        return Err(TransportError::Io(format!(
            "refusing to use socket dir owned by uid {} (expected {}): {}",
            meta.uid(),
            expected_uid,
            parent.display()
        )));
    }
    fs::set_permissions(parent, fs::Permissions::from_mode(0o700))
        .map_err(|e| TransportError::Io(format!("failed to secure socket dir permissions: {e}")))?;
    Ok(())
}

#[cfg(unix)]
fn start_unix_server<F>(
    endpoint: ControlEndpoint,
    handler: Arc<F>,
) -> Result<ControlServerGuard, TransportError>
where
    F: Fn(ControlRequest) -> ControlResponse + Send + Sync + 'static,
{
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};

    let path = endpoint.path();
    if let Some(parent) = path.parent() {
        prepare_unix_socket_parent(parent, endpoint.is_custom)?;
    }

    if path.exists() {
        if UnixStream::connect(path).is_ok() {
            return Err(TransportError::Io(format!(
                "another Frosted instance is already listening at {}",
                path.display()
            )));
        }
        fs::remove_file(path)
            .map_err(|e| TransportError::Io(format!("failed to remove stale socket: {e}")))?;
    }

    // Because the managed parent directory is already locked to 0700 for current UID,
    // binding then tightening the socket file itself to 0600 leaves no cross-user exposure window.
    let listener = UnixListener::bind(path)
        .map_err(|e| TransportError::Io(format!("failed to bind control socket: {e}")))?;
    if let Err(err) = fs::set_permissions(path, fs::Permissions::from_mode(0o600)) {
        let _ = fs::remove_file(path);
        return Err(TransportError::Io(format!(
            "failed to secure control socket permissions: {err}"
        )));
    }

    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_loop = Arc::clone(&shutdown);
    let join_handle = thread::spawn(move || {
        for incoming in listener.incoming() {
            if shutdown_loop.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = incoming else {
                continue;
            };
            let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
            let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
            spawn_request_worker(stream, None, Arc::clone(&handler));
        }
    });

    Ok(ControlServerGuard {
        shutdown,
        endpoint,
        join_handle: Some(join_handle),
    })
}

#[cfg(windows)]
#[derive(Debug, Serialize, Deserialize)]
struct WindowsEndpointFile {
    port: u16,
    token: String,
}

#[cfg(windows)]
fn generate_random_hex_token() -> Result<String, TransportError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)
        .map_err(|e| TransportError::Io(format!("failed to generate control token: {e}")))?;
    let mut out = String::with_capacity(64);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    Ok(out)
}

#[cfg(windows)]
fn start_windows_server<F>(
    endpoint: ControlEndpoint,
    handler: Arc<F>,
) -> Result<ControlServerGuard, TransportError>
where
    F: Fn(ControlRequest) -> ControlResponse + Send + Sync + 'static,
{
    use std::net::TcpListener;

    let path = endpoint.path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| TransportError::Io(format!("failed to create control dir: {e}")))?;
    }

    if path.exists() {
        // Verify with an authenticated GetState probe so an unrelated process reusing an old
        // port after a crash never locks Frosted out permanently.
        if matches!(
            send_windows(&endpoint, &ControlRequest::GetState),
            Ok(ControlResponse::Ok { .. })
        ) {
            return Err(TransportError::Io(format!(
                "another Frosted instance is already listening via {}",
                path.display()
            )));
        }
        let _ = fs::remove_file(path);
    }

    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| TransportError::Io(format!("failed to bind loopback control port: {e}")))?;
    let port = listener
        .local_addr()
        .map_err(|e| TransportError::Io(format!("failed to inspect local port: {e}")))?
        .port();
    let token = generate_random_hex_token()?;

    let payload = serde_json::to_string(&WindowsEndpointFile {
        port,
        token: token.clone(),
    })
    .map_err(|e| TransportError::Io(format!("failed to serialize endpoint file: {e}")))?;
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    fs::write(&tmp, payload)
        .map_err(|e| TransportError::Io(format!("failed to write endpoint file: {e}")))?;
    fs::rename(&tmp, path)
        .map_err(|e| TransportError::Io(format!("failed to publish endpoint file: {e}")))?;

    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_loop = Arc::clone(&shutdown);
    let token_arc = Arc::new(token);
    let join_handle = thread::spawn(move || {
        for incoming in listener.incoming() {
            if shutdown_loop.load(Ordering::SeqCst) {
                break;
            }
            let Ok(stream) = incoming else {
                continue;
            };
            let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
            let _ = stream.set_write_timeout(Some(IO_TIMEOUT));
            spawn_request_worker(stream, Some(Arc::clone(&token_arc)), Arc::clone(&handler));
        }
    });

    Ok(ControlServerGuard {
        shutdown,
        endpoint,
        port,
        join_handle: Some(join_handle),
    })
}

pub struct ControlClient;

impl ControlClient {
    pub fn send(
        endpoint: &ControlEndpoint,
        request: &ControlRequest,
    ) -> Result<ControlResponse, TransportError> {
        #[cfg(unix)]
        {
            send_unix(endpoint, request)
        }
        #[cfg(windows)]
        {
            send_windows(endpoint, request)
        }
    }

    /// Sends a request to the running GUI instance, optionally spawning Frosted on demand
    /// (preferring `$APPIMAGE` on Linux) when not currently running.
    pub fn send_with_auto_launch(
        endpoint: &ControlEndpoint,
        request: &ControlRequest,
        auto_launch: bool,
    ) -> Result<ControlResponse, TransportError> {
        match Self::send(endpoint, request) {
            Ok(resp) => Ok(resp),
            Err(TransportError::NotRunning(_)) if auto_launch => {
                spawn_gui_process(endpoint)?;
                wait_for_endpoint_ready(endpoint, AUTO_LAUNCH_TIMEOUT)?;

                // If `Toggle` triggered launching Frosted from a stopped state, the user's
                // intent is to bring the overlay up (not immediately hide the freshly launched window).
                let effective_req = match request {
                    ControlRequest::SetVisibility {
                        action: VisibilityAction::Toggle,
                    } => ControlRequest::SetVisibility {
                        action: VisibilityAction::Show,
                    },
                    other => other.clone(),
                };
                Self::send(endpoint, &effective_req)
            }
            Err(err) => Err(err),
        }
    }

    /// Single-instance check executed before initializing a new GUI window.
    /// Returns `true` when an existing Frosted instance handled the activation.
    pub fn try_wake_existing_instance(endpoint: &ControlEndpoint, start_hidden: bool) -> bool {
        let req = if start_hidden {
            ControlRequest::GetState
        } else {
            ControlRequest::SetVisibility {
                action: VisibilityAction::Show,
            }
        };
        matches!(Self::send(endpoint, &req), Ok(ControlResponse::Ok { .. }))
    }
}

#[cfg(unix)]
fn send_unix(
    endpoint: &ControlEndpoint,
    request: &ControlRequest,
) -> Result<ControlResponse, TransportError> {
    use std::os::unix::net::UnixStream;

    let stream = UnixStream::connect(endpoint.path()).map_err(|e| match e.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused => {
            TransportError::NotRunning("Frosted is not running".to_string())
        }
        _ => TransportError::Io(format!("failed to connect to Frosted control socket: {e}")),
    })?;

    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));

    send_framed_stream(stream, None, request)
}

#[cfg(windows)]
fn send_windows(
    endpoint: &ControlEndpoint,
    request: &ControlRequest,
) -> Result<ControlResponse, TransportError> {
    use std::net::TcpStream;

    let raw = fs::read_to_string(endpoint.path())
        .map_err(|_| TransportError::NotRunning("Frosted is not running".to_string()))?;
    let info = serde_json::from_str::<WindowsEndpointFile>(&raw)
        .map_err(|_| TransportError::NotRunning("Frosted is not running".to_string()))?;

    let stream = TcpStream::connect(("127.0.0.1", info.port)).map_err(|e| match e.kind() {
        io::ErrorKind::ConnectionRefused | io::ErrorKind::NotFound => {
            TransportError::NotRunning("Frosted is not running".to_string())
        }
        _ => TransportError::Io(format!("failed to connect to Frosted control port: {e}")),
    })?;

    let _ = stream.set_read_timeout(Some(IO_TIMEOUT));
    let _ = stream.set_write_timeout(Some(IO_TIMEOUT));

    send_framed_stream(stream, Some(info.token), request)
}

pub fn resolve_launch_executable_from(
    appimage_env: Option<&Path>,
    current_exe: Option<&Path>,
) -> Result<PathBuf, TransportError> {
    if let Some(appimage) = appimage_env {
        if !appimage.as_os_str().is_empty() && appimage.is_file() {
            return Ok(appimage.to_path_buf());
        }
    }
    current_exe
        .map(Path::to_path_buf)
        .ok_or_else(|| TransportError::Io("unable to locate Frosted executable".to_string()))
}

fn spawn_gui_process(endpoint: &ControlEndpoint) -> Result<(), TransportError> {
    let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from);
    let current = std::env::current_exe().ok();
    let exe = resolve_launch_executable_from(appimage.as_deref(), current.as_deref())?;

    let mut cmd = if is_path_inside_current_appdir(&exe) {
        // Extracted AppDir fallback (no valid $APPIMAGE): binary depends on its bundled $APPDIR libs.
        Command::new(&exe)
    } else {
        host_command(&exe)
    };
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        cmd.creation_flags(CREATE_NEW_PROCESS_GROUP | DETACHED_PROCESS);
    }

    // Propagate custom control endpoint when explicitly configured.
    if endpoint.is_custom || std::env::var_os(ENV_CONTROL_ENDPOINT).is_some() {
        cmd.env(ENV_CONTROL_ENDPOINT, endpoint.path());
    }

    let mut child = cmd.spawn().map_err(|e| {
        TransportError::Io(format!(
            "failed to auto-launch Frosted ({}): {e}",
            exe.display()
        ))
    })?;

    // Reap the spawned child asynchronously so long-lived `frosted mcp` sessions never
    // accumulate `<defunct>` zombie processes after `frosted_quit`.
    let _ = thread::Builder::new()
        .name("frosted-child-reaper".into())
        .spawn(move || {
            let _ = child.wait();
        });

    Ok(())
}

fn wait_for_endpoint_ready(
    endpoint: &ControlEndpoint,
    timeout: Duration,
) -> Result<(), TransportError> {
    let deadline = Instant::now() + timeout;
    let mut delay_ms = 50u64;
    while Instant::now() < deadline {
        match ControlClient::send(endpoint, &ControlRequest::GetState) {
            Ok(ControlResponse::Ok { .. }) => return Ok(()),
            Ok(ControlResponse::Err { message, .. }) => return Err(TransportError::Io(message)),
            Err(TransportError::NotRunning(_)) => {
                let remaining = deadline.saturating_duration_since(Instant::now());
                thread::sleep(Duration::from_millis(delay_ms).min(remaining));
                delay_ms = (delay_ms + 30).min(200);
            }
            Err(err) => return Err(err),
        }
    }
    Err(TransportError::Timeout(
        "Frosted started, but its control endpoint did not become ready in time".to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backdrop::policy::{BackdropStrategy, GnomeExtensionState, MonitorRect};
    use crate::backdrop::BackdropInfo;
    use crate::config::{AppSettings, ResolvedLanguage};
    use crate::control::protocol::{ControlSnapshot, MonitorInfo};
    use std::sync::atomic::AtomicUsize;
    use tempfile::tempdir;

    fn dummy_snapshot(visible: bool) -> ControlSnapshot {
        ControlSnapshot {
            running: true,
            visible,
            position_supported: true,
            position_applied: None,
            window_rect: None,
            settings: AppSettings::default(),
            backdrop: BackdropInfo {
                has_native_compositor_blur: false,
                supports_gnome_extension: true,
                gnome_extension_state: GnomeExtensionState::NotInstalled,
                gnome_extension_update_available: false,
                strategy: BackdropStrategy::GnomeShellHost,
            },
            effective_language: ResolvedLanguage::En,
            monitors: vec![MonitorInfo::from_rect(
                0,
                Some("DP-1".into()),
                MonitorRect {
                    x: 0,
                    y: 0,
                    width: 1920,
                    height: 1080,
                    scale_factor: 1.0,
                },
                true,
            )],
            notes: vec![],
            available_textures: None,
            preset_palettes: None,
        }
    }

    #[test]
    fn round_trips_requests_and_cleans_up_socket_on_drop() {
        let dir = tempdir().expect("tempdir");
        let sock_path = dir.path().join("control.sock");
        let endpoint = ControlEndpoint::from_path(sock_path.clone());

        assert!(matches!(
            ControlClient::send(&endpoint, &ControlRequest::GetState),
            Err(TransportError::NotRunning(_))
        ));

        {
            let _guard = ControlServer::start(endpoint.clone(), |req| match req {
                ControlRequest::GetState => ControlResponse::ok(dummy_snapshot(true)),
                ControlRequest::SetVisibility {
                    action: VisibilityAction::Hide,
                } => ControlResponse::ok(dummy_snapshot(false)),
                _ => ControlResponse::err("unsupported", "unexpected request"),
            })
            .expect("start server");

            assert!(sock_path.exists());

            let resp =
                ControlClient::send(&endpoint, &ControlRequest::GetState).expect("get state");
            match resp {
                ControlResponse::Ok { data } => {
                    assert!(data.running);
                    assert!(data.visible);
                }
                other => panic!("unexpected response: {other:?}"),
            }

            // Second server on same live socket must fail instead of stealing the socket.
            assert!(ControlServer::start(endpoint.clone(), |_| {
                ControlResponse::err("unused", "unused")
            })
            .is_err());

            let hide = ControlClient::send(
                &endpoint,
                &ControlRequest::SetVisibility {
                    action: VisibilityAction::Hide,
                },
            )
            .expect("hide");
            assert!(matches!(hide, ControlResponse::Ok { data } if !data.visible));
        }

        // Guard dropped: socket file removed cleanly.
        assert!(!sock_path.exists());
    }

    #[test]
    fn handles_concurrent_client_requests_reliably() {
        let dir = tempdir().expect("tempdir");
        let sock_path = dir.path().join("concurrent.sock");
        let endpoint = ControlEndpoint::from_path(sock_path);
        let counter = Arc::new(AtomicUsize::new(0));
        let counter_srv = Arc::clone(&counter);

        let _guard = ControlServer::start(endpoint.clone(), move |_| {
            counter_srv.fetch_add(1, Ordering::SeqCst);
            ControlResponse::ok(dummy_snapshot(true))
        })
        .expect("start concurrent server");

        let handles: Vec<_> = (0..8)
            .map(|_| {
                let ep = endpoint.clone();
                thread::spawn(move || {
                    let resp =
                        ControlClient::send(&ep, &ControlRequest::GetState).expect("client send");
                    assert!(matches!(resp, ControlResponse::Ok { data } if data.running));
                })
            })
            .collect();

        for h in handles {
            h.join().expect("worker join");
        }
        assert_eq!(counter.load(Ordering::SeqCst), 8);
    }

    #[cfg(unix)]
    #[test]
    fn recovers_from_stale_socket_and_rejects_oversized_frame() {
        use std::os::unix::net::UnixStream;

        let dir = tempdir().expect("tempdir");
        let sock_path = dir.path().join("stale.sock");
        fs::write(&sock_path, b"").expect("create stale marker");
        let endpoint = ControlEndpoint::from_path(sock_path.clone());

        let _guard = ControlServer::start(endpoint.clone(), |_| {
            ControlResponse::ok(dummy_snapshot(true))
        })
        .expect("start server over stale socket");

        let mut raw = UnixStream::connect(&sock_path).expect("connect raw");
        let oversized = vec![b'a'; MAX_FRAME_BYTES + 128];
        let _ = raw.write_all(&oversized);
        let _ = raw.flush();
        let reply = read_bounded_line(&mut raw, MAX_FRAME_BYTES).expect("read error reply");
        assert!(reply.contains("frame_too_large"));

        let resp = ControlClient::send(&endpoint, &ControlRequest::GetState).expect("still alive");
        assert!(matches!(resp, ControlResponse::Ok { .. }));
    }

    #[test]
    fn resolve_launch_executable_prefers_existing_appimage() {
        let dir = tempdir().expect("tempdir");
        let appimage = dir.path().join("Frosted_0.1.0.AppImage");
        let mounted_bin = dir.path().join("frosted");
        fs::write(&appimage, b"stub").expect("write stub appimage");
        fs::write(&mounted_bin, b"stub").expect("write stub bin");

        let chosen = resolve_launch_executable_from(Some(&appimage), Some(&mounted_bin))
            .expect("resolve exe");
        assert_eq!(chosen, appimage);

        let missing = dir.path().join("missing.AppImage");
        let fallback = resolve_launch_executable_from(Some(&missing), Some(&mounted_bin))
            .expect("resolve fallback");
        assert_eq!(fallback, mounted_bin);
    }
}
