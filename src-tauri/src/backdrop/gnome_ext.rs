#[cfg(target_os = "linux")]
use crate::backdrop::policy::GnomeExtensionState;
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::process::Command;
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "linux")]
use std::sync::OnceLock;

#[cfg(target_os = "linux")]
pub const EXTENSION_UUID: &str = "frosted-blur@jovijovi";
#[cfg(target_os = "linux")]
const DBUS_DEST: &str = "io.github.jovijovi.Frosted.GnomeBlur";
#[cfg(target_os = "linux")]
const DBUS_PATH: &str = "/io/github/jovijovi/Frosted/GnomeBlur";
#[cfg(target_os = "linux")]
const DBUS_IFACE: &str = "io.github.jovijovi.Frosted.GnomeBlur";

#[cfg(target_os = "linux")]
const EMBEDDED_METADATA_JSON: &str = include_str!("../../gnome-extension/metadata.json");
#[cfg(target_os = "linux")]
const EMBEDDED_EXTENSION_JS: &str = include_str!("../../gnome-extension/extension.js");

/// Tracks whether this process has activated or observed the GNOME extension, so
/// pure Standalone users never spawn a background D-Bus worker or send D-Bus calls.
#[cfg(target_os = "linux")]
static GNOME_EXT_TOUCHED: AtomicBool = AtomicBool::new(false);

#[cfg(target_os = "linux")]
pub fn default_data_home() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
        if !xdg.is_empty() {
            return Some(PathBuf::from(xdg));
        }
    }
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))
}

#[cfg(target_os = "linux")]
pub fn extension_dir(data_home: &Path) -> PathBuf {
    data_home
        .join("gnome-shell")
        .join("extensions")
        .join(EXTENSION_UUID)
}

#[cfg(target_os = "linux")]
pub fn install_extension_files(data_home: &Path) -> Result<PathBuf, String> {
    let dir = extension_dir(data_home);
    fs::create_dir_all(&dir).map_err(|e| format!("failed to create extension dir: {e}"))?;
    fs::write(dir.join("metadata.json"), EMBEDDED_METADATA_JSON)
        .map_err(|e| format!("failed to write metadata.json: {e}"))?;
    fs::write(dir.join("extension.js"), EMBEDDED_EXTENSION_JS)
        .map_err(|e| format!("failed to write extension.js: {e}"))?;
    Ok(dir)
}

#[cfg(target_os = "linux")]
pub fn uninstall_extension_files(data_home: &Path) -> Result<(), String> {
    let dir = extension_dir(data_home);
    if dir.exists() {
        fs::remove_dir_all(&dir).map_err(|e| format!("failed to remove extension dir: {e}"))?;
    }
    Ok(())
}

#[cfg(target_os = "linux")]
pub fn is_extension_installed_on_disk(data_home: &Path) -> bool {
    let dir = extension_dir(data_home);
    dir.join("metadata.json").is_file() && dir.join("extension.js").is_file()
}

/// Pure helper updating a GNOME GSettings `as` array string (e.g. `['a', 'b']` or `@as []`)
/// to include or exclude `EXTENSION_UUID` so newly installed extensions activate automatically
/// upon the next GNOME Shell login.
#[cfg(target_os = "linux")]
pub fn update_gsettings_extension_list(raw: &str, uuid: &str, enable: bool) -> String {
    let trimmed = raw.trim();
    let mut items: Vec<String> = Vec::new();
    let mut chars = trimmed.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\'' {
            let mut val = String::new();
            for next in chars.by_ref() {
                if next == '\'' {
                    break;
                }
                val.push(next);
            }
            if !val.is_empty() && !items.contains(&val) {
                items.push(val);
            }
        }
    }

    if enable {
        if !items.iter().any(|x| x == uuid) {
            items.push(uuid.to_string());
        }
    } else {
        items.retain(|x| x != uuid);
    }

    if items.is_empty() {
        "@as []".to_string()
    } else {
        let quoted: Vec<String> = items.into_iter().map(|s| format!("'{s}'")).collect();
        format!("[{}]", quoted.join(", "))
    }
}

#[cfg(target_os = "linux")]
fn set_gsettings_enabled_extension(enable: bool) {
    let Ok(out) = Command::new("gsettings")
        .args(["get", "org.gnome.shell", "enabled-extensions"])
        .output()
    else {
        return;
    };
    if !out.status.success() {
        return;
    }
    let current = String::from_utf8_lossy(&out.stdout);
    let updated = update_gsettings_extension_list(&current, EXTENSION_UUID, enable);
    let _ = Command::new("gsettings")
        .args(["set", "org.gnome.shell", "enabled-extensions", &updated])
        .output();
}

#[cfg(target_os = "linux")]
fn run_dbus_future<T, F>(fut: F) -> Result<T, String>
where
    F: std::future::Future<Output = Result<T, String>>,
{
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("tokio init failed: {e}"))?;
    rt.block_on(fut)
}

#[cfg(target_os = "linux")]
pub fn dbus_ping_active() -> bool {
    let active = run_dbus_future(async {
        let conn = zbus::Connection::session()
            .await
            .map_err(|e| e.to_string())?;
        let proxy = zbus::Proxy::new(&conn, DBUS_DEST, DBUS_PATH, DBUS_IFACE)
            .await
            .map_err(|e| e.to_string())?;
        let _status: (bool, u32) = proxy
            .call("GetStatus", &())
            .await
            .map_err(|e| e.to_string())?;
        Ok(())
    })
    .is_ok();
    if active {
        GNOME_EXT_TOUCHED.store(true, Ordering::SeqCst);
    }
    active
}

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy)]
struct GnomeBlurCommand {
    radius: u32,
    corner_radius: u32,
    enabled: bool,
}

#[cfg(target_os = "linux")]
fn gnome_blur_sender() -> &'static tokio::sync::mpsc::UnboundedSender<GnomeBlurCommand> {
    static SENDER: OnceLock<tokio::sync::mpsc::UnboundedSender<GnomeBlurCommand>> = OnceLock::new();
    SENDER.get_or_init(|| {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<GnomeBlurCommand>();
        std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let mut conn: Option<zbus::Connection> = None;
                // Async recv() yields cleanly so zbus's internal socket task is never starved.
                while let Some(mut cmd) = rx.recv().await {
                    while let Ok(newer) = rx.try_recv() {
                        cmd = newer;
                    }
                    if conn.is_none() {
                        conn = zbus::Connection::session().await.ok();
                    }
                    let Some(ref session) = conn else {
                        continue;
                    };
                    match zbus::Proxy::new(session, DBUS_DEST, DBUS_PATH, DBUS_IFACE).await {
                        Ok(proxy) => {
                            if proxy
                                .call_noreply("SetBlur", &(cmd.radius, cmd.corner_radius, cmd.enabled))
                                .await
                                .is_err()
                            {
                                // Reset cached connection if bus dropped.
                                conn = None;
                            }
                        }
                        Err(_) => {
                            conn = None;
                        }
                    }
                }
            });
        });
        tx
    })
}

#[cfg(target_os = "linux")]
pub fn apply_gnome_extension_blur(radius: u32, corner_radius: u32, enabled: bool) -> bool {
    if !enabled && !GNOME_EXT_TOUCHED.load(Ordering::SeqCst) {
        // Pure Standalone mode with untouched extension: zero D-Bus traffic and zero worker spawn.
        return true;
    }
    if enabled {
        GNOME_EXT_TOUCHED.store(true, Ordering::SeqCst);
    }
    gnome_blur_sender()
        .send(GnomeBlurCommand {
            radius,
            corner_radius,
            enabled,
        })
        .is_ok()
}

#[cfg(target_os = "linux")]
fn set_blur_sync(radius: u32, corner_radius: u32, enabled: bool) {
    let _ = run_dbus_future(async move {
        let conn = zbus::Connection::session()
            .await
            .map_err(|e| e.to_string())?;
        let proxy = zbus::Proxy::new(&conn, DBUS_DEST, DBUS_PATH, DBUS_IFACE)
            .await
            .map_err(|e| e.to_string())?;
        proxy
            .call_noreply("SetBlur", &(radius, corner_radius, enabled))
            .await
            .map_err(|e| e.to_string())
    });
}

#[cfg(target_os = "linux")]
fn gnome_shell_knows_extension() -> bool {
    Command::new("gnome-extensions")
        .args(["info", EXTENSION_UUID])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
pub fn probe_extension_state() -> GnomeExtensionState {
    if dbus_ping_active() {
        return GnomeExtensionState::Active;
    }
    let Some(data_home) = default_data_home() else {
        return GnomeExtensionState::NotInstalled;
    };
    if !is_extension_installed_on_disk(&data_home) {
        return GnomeExtensionState::NotInstalled;
    }
    if gnome_shell_knows_extension() {
        GnomeExtensionState::InstalledDisabled
    } else {
        GnomeExtensionState::InstalledNeedsRelogin
    }
}

/// Best-effort startup activation if the user already selected `GnomeExtension` mode
/// and just logged back in after installing.
#[cfg(target_os = "linux")]
pub fn try_enable_if_installed_disabled() -> GnomeExtensionState {
    let state = probe_extension_state();
    if state == GnomeExtensionState::InstalledDisabled {
        let _ = Command::new("gnome-extensions")
            .args(["enable", EXTENSION_UUID])
            .output();
        std::thread::sleep(std::time::Duration::from_millis(120));
        return probe_extension_state();
    }
    state
}

#[cfg(target_os = "linux")]
pub fn install_and_enable() -> Result<GnomeExtensionState, String> {
    let data_home =
        default_data_home().ok_or_else(|| "cannot resolve XDG_DATA_HOME / HOME".to_string())?;
    install_extension_files(&data_home)?;

    let enable_ok = Command::new("gnome-extensions")
        .args(["enable", EXTENSION_UUID])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    // Ensure UUID is registered in enabled-extensions so logging out & back in activates it automatically.
    if !enable_ok {
        set_gsettings_enabled_extension(true);
    }

    std::thread::sleep(std::time::Duration::from_millis(120));
    Ok(probe_extension_state())
}

#[cfg(target_os = "linux")]
pub fn uninstall_and_disable() -> Result<GnomeExtensionState, String> {
    if GNOME_EXT_TOUCHED.swap(false, Ordering::SeqCst) {
        set_blur_sync(0, 0, false);
    }
    let _ = Command::new("gnome-extensions")
        .args(["disable", EXTENSION_UUID])
        .output();
    set_gsettings_enabled_extension(false);

    if let Some(data_home) = default_data_home() {
        uninstall_extension_files(&data_home)?;
    }

    Ok(GnomeExtensionState::NotInstalled)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn installs_and_uninstalls_embedded_gnome_extension_cleanly() {
        let dir = tempdir().expect("create tempdir");
        assert!(!is_extension_installed_on_disk(dir.path()));

        let installed_dir = install_extension_files(dir.path()).expect("install extension");
        assert!(is_extension_installed_on_disk(dir.path()));
        let metadata = fs::read_to_string(installed_dir.join("metadata.json")).expect("read meta");
        assert!(metadata.contains(EXTENSION_UUID));
        assert!(metadata.contains("\"50\""));

        let js = fs::read_to_string(installed_dir.join("extension.js")).expect("read js");
        assert!(js.contains("Shell.BlurEffect"));
        assert!(js.contains("Shell.BlurMode.BACKGROUND"));
        assert!(js.contains("io.github.jovijovi.Frosted.GnomeBlur"));
        assert!(js.contains("effect.sigma"));

        uninstall_extension_files(dir.path()).expect("uninstall extension");
        assert!(!is_extension_installed_on_disk(dir.path()));
        assert!(!installed_dir.exists());
    }

    #[test]
    fn updates_gsettings_enabled_extensions_list_idempotently() {
        assert_eq!(
            update_gsettings_extension_list("@as []", EXTENSION_UUID, true),
            "['frosted-blur@jovijovi']"
        );
        assert_eq!(
            update_gsettings_extension_list(
                "['ubuntu-dock@ubuntu.com']",
                EXTENSION_UUID,
                true
            ),
            "['ubuntu-dock@ubuntu.com', 'frosted-blur@jovijovi']"
        );
        assert_eq!(
            update_gsettings_extension_list(
                "['ubuntu-dock@ubuntu.com', 'frosted-blur@jovijovi']",
                EXTENSION_UUID,
                true
            ),
            "['ubuntu-dock@ubuntu.com', 'frosted-blur@jovijovi']"
        );
        assert_eq!(
            update_gsettings_extension_list(
                "['ubuntu-dock@ubuntu.com', 'frosted-blur@jovijovi']",
                EXTENSION_UUID,
                false
            ),
            "['ubuntu-dock@ubuntu.com']"
        );
        assert_eq!(
            update_gsettings_extension_list("['frosted-blur@jovijovi']", EXTENSION_UUID, false),
            "@as []"
        );
    }
}
