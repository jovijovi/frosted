#[cfg(target_os = "linux")]
use crate::backdrop::policy::GnomeExtensionState;
#[cfg(target_os = "linux")]
use crate::host_env::host_command;
#[cfg(target_os = "linux")]
use std::fs;
#[cfg(target_os = "linux")]
use std::path::{Path, PathBuf};
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "linux")]
use std::sync::OnceLock;

#[cfg(target_os = "linux")]
pub const EXTENSION_UUID: &str = "frosted-blur@jovijovi";
#[cfg(target_os = "linux")]
pub const EMBEDDED_EXTENSION_VERSION: u32 = 2;
#[cfg(target_os = "linux")]
const DBUS_DEST: &str = "io.github.jovijovi.Frosted.GnomeBlur";
#[cfg(target_os = "linux")]
const DBUS_PATH: &str = "/io/github/jovijovi/Frosted/GnomeBlur";
#[cfg(target_os = "linux")]
const DBUS_IFACE: &str = "io.github.jovijovi.Frosted.GnomeBlur";

#[cfg(target_os = "linux")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GnomeExtensionProbe {
    pub state: GnomeExtensionState,
    pub update_available: bool,
}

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

#[cfg(target_os = "linux")]
pub fn is_extension_on_disk_current(data_home: &Path) -> bool {
    let dir = extension_dir(data_home);
    let Ok(meta) = fs::read_to_string(dir.join("metadata.json")) else {
        return false;
    };
    let Ok(js) = fs::read_to_string(dir.join("extension.js")) else {
        return false;
    };
    meta == EMBEDDED_METADATA_JSON && js == EMBEDDED_EXTENSION_JS
}

#[cfg(target_os = "linux")]
pub fn classify_extension_probe(
    running_version: Option<u32>,
    installed_on_disk: bool,
    disk_matches_embedded: bool,
    gnome_shell_knows: bool,
) -> GnomeExtensionProbe {
    if let Some(version) = running_version {
        if version >= EMBEDDED_EXTENSION_VERSION {
            // Never offer an update (or downgrade) when the running extension is already at or
            // newer than our embedded version.
            return GnomeExtensionProbe {
                state: GnomeExtensionState::Active,
                update_available: false,
            };
        }
        // Running an older in-memory extension (e.g. v1): blur is still live in GNOME Shell.
        // Once disk has the updated files, keep compositor blur active via ActiveNeedsRelogin
        // so the UI avoids stacking Standalone haze over live v1 blur while prompting relogin.
        if disk_matches_embedded {
            return GnomeExtensionProbe {
                state: GnomeExtensionState::ActiveNeedsRelogin,
                update_available: false,
            };
        }
        return GnomeExtensionProbe {
            state: GnomeExtensionState::Active,
            update_available: true,
        };
    }

    if !installed_on_disk {
        return GnomeExtensionProbe {
            state: GnomeExtensionState::NotInstalled,
            update_available: false,
        };
    }

    let state = if gnome_shell_knows {
        GnomeExtensionState::InstalledDisabled
    } else {
        GnomeExtensionState::InstalledNeedsRelogin
    };
    GnomeExtensionProbe {
        state,
        update_available: !disk_matches_embedded,
    }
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
    let Ok(out) = host_command("gsettings")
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
    let _ = host_command("gsettings")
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
pub fn dbus_probe_running_version() -> Option<u32> {
    let version = run_dbus_future(async {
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
        // Older v1 extensions did not export GetVersion; only treat UnknownMethod as v1.
        let running_ver: u32 = match proxy.call::<_, _, u32>("GetVersion", &()).await {
            Ok(v) => v,
            Err(zbus::Error::MethodError(ref name, _, _))
                if name.as_str() == "org.freedesktop.DBus.Error.UnknownMethod" =>
            {
                1
            }
            Err(err) => return Err(err.to_string()),
        };
        Ok(running_ver)
    })
    .ok();
    if version.is_some() {
        GNOME_EXT_TOUCHED.store(true, Ordering::SeqCst);
    }
    version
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
    host_command("gnome-extensions")
        .args(["info", EXTENSION_UUID])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
pub fn probe_extension() -> GnomeExtensionProbe {
    let running_version = dbus_probe_running_version();
    let Some(data_home) = default_data_home() else {
        return classify_extension_probe(running_version, false, false, false);
    };
    let installed_on_disk = is_extension_installed_on_disk(&data_home);
    let disk_current = installed_on_disk && is_extension_on_disk_current(&data_home);
    let gnome_knows = if running_version.is_none() && installed_on_disk {
        gnome_shell_knows_extension()
    } else {
        running_version.is_some()
    };
    classify_extension_probe(running_version, installed_on_disk, disk_current, gnome_knows)
}

/// Best-effort startup activation if the user already selected `GnomeExtension` mode
/// and just logged back in after installing.
#[cfg(target_os = "linux")]
pub fn try_enable_if_installed_disabled() -> GnomeExtensionProbe {
    let probe = probe_extension();
    if probe.state == GnomeExtensionState::InstalledDisabled {
        let _ = host_command("gnome-extensions")
            .args(["enable", EXTENSION_UUID])
            .output();
        std::thread::sleep(std::time::Duration::from_millis(120));
        return probe_extension();
    }
    probe
}

#[cfg(target_os = "linux")]
pub fn install_and_enable() -> Result<GnomeExtensionProbe, String> {
    let data_home =
        default_data_home().ok_or_else(|| "cannot resolve XDG_DATA_HOME / HOME".to_string())?;
    install_extension_files(&data_home)?;

    let enable_ok = host_command("gnome-extensions")
        .args(["enable", EXTENSION_UUID])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);

    // Ensure UUID is registered in enabled-extensions so logging out & back in activates it automatically.
    if !enable_ok {
        set_gsettings_enabled_extension(true);
    }

    std::thread::sleep(std::time::Duration::from_millis(120));
    Ok(probe_extension())
}

#[cfg(target_os = "linux")]
pub fn uninstall_and_disable() -> Result<GnomeExtensionProbe, String> {
    if GNOME_EXT_TOUCHED.swap(false, Ordering::SeqCst) {
        set_blur_sync(0, 0, false);
    }
    let _ = host_command("gnome-extensions")
        .args(["disable", EXTENSION_UUID])
        .output();
    set_gsettings_enabled_extension(false);

    if let Some(data_home) = default_data_home() {
        uninstall_extension_files(&data_home)?;
    }

    Ok(GnomeExtensionProbe {
        state: GnomeExtensionState::NotInstalled,
        update_available: false,
    })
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
        assert!(is_extension_on_disk_current(dir.path()));
        let metadata = fs::read_to_string(installed_dir.join("metadata.json")).expect("read meta");
        assert!(metadata.contains(EXTENSION_UUID));
        assert!(metadata.contains("\"50\""));
        assert!(metadata.contains(&format!("\"version\": {EMBEDDED_EXTENSION_VERSION}")));

        let js = fs::read_to_string(installed_dir.join("extension.js")).expect("read js");
        assert!(js.contains(&format!(
            "const EXTENSION_VERSION = {EMBEDDED_EXTENSION_VERSION};"
        )));
        assert!(js.contains("Shell.BlurEffect"));
        assert!(js.contains("Shell.BlurMode.BACKGROUND"));
        assert!(js.contains("io.github.jovijovi.Frosted.GnomeBlur"));
        assert!(js.contains("effect.sigma"));
        assert!(js.contains("GetVersion"));
        assert!(js.contains("'damaged'"));
        assert!(js.contains("queue_repaint"));

        fs::write(installed_dir.join("extension.js"), "// old v1").expect("downgrade disk file");
        assert!(!is_extension_on_disk_current(dir.path()));

        uninstall_extension_files(dir.path()).expect("uninstall extension");
        assert!(!is_extension_installed_on_disk(dir.path()));
        assert!(!installed_dir.exists());
    }

    #[test]
    fn classifies_running_outdated_and_updated_extension_states() {
        // v1 running & v1 on disk -> Active with update_available
        assert_eq!(
            classify_extension_probe(Some(1), true, false, true),
            GnomeExtensionProbe {
                state: GnomeExtensionState::Active,
                update_available: true,
            }
        );
        // v1 still running in GNOME Shell memory after user wrote v2 to disk -> ActiveNeedsRelogin
        assert_eq!(
            classify_extension_probe(Some(1), true, true, true),
            GnomeExtensionProbe {
                state: GnomeExtensionState::ActiveNeedsRelogin,
                update_available: false,
            }
        );
        // v2 running & v2 on disk -> Active, up to date
        assert_eq!(
            classify_extension_probe(Some(EMBEDDED_EXTENSION_VERSION), true, true, true),
            GnomeExtensionProbe {
                state: GnomeExtensionState::Active,
                update_available: false,
            }
        );
        // Newer v3 running -> Active, never offers a downgrade update
        assert_eq!(
            classify_extension_probe(Some(EMBEDDED_EXTENSION_VERSION + 1), true, false, true),
            GnomeExtensionProbe {
                state: GnomeExtensionState::Active,
                update_available: false,
            }
        );
        // Not installed
        assert_eq!(
            classify_extension_probe(None, false, false, false),
            GnomeExtensionProbe {
                state: GnomeExtensionState::NotInstalled,
                update_available: false,
            }
        );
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
