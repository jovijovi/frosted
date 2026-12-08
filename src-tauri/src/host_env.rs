use std::ffi::OsStr;
#[cfg(target_os = "linux")]
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

/// AppImage-owned identity variables that must not leak into spawned host commands
/// or a freshly auto-launched AppImage instance.
/// Note: `APPIMAGE_EXTRACT_AND_RUN` is intentionally preserved because users set it
/// on FUSE-less hosts so newly launched AppImages can self-extract without `libfuse`.
#[cfg(target_os = "linux")]
const APPIMAGE_DROP_KEYS: &[&str] = &["APPDIR", "APPIMAGE", "ARGV0", "OWD"];

/// Single-path variables injected by `linuxdeploy-plugin-gtk.sh` / AppRun pointing inside `$APPDIR`.
#[cfg(target_os = "linux")]
const APPIMAGE_PREFIXED_SINGLE_KEYS: &[&str] = &[
    "GTK_DATA_PREFIX",
    "GTK_EXE_PREFIX",
    "GTK_IM_MODULE_FILE",
    "GTK_IM_MODULE_DIR",
    "GDK_PIXBUF_MODULE_FILE",
    "GDK_PIXBUF_MODULEDIR",
    "GIO_MODULE_DIR",
    "GST_PLUGIN_SCANNER",
    "GST_PLUGIN_SCANNER_1_0",
    "QT_QPA_PLATFORM_PLUGIN_PATH",
    "PYTHONHOME",
];

/// Colon-delimited search path variables into which AppImage / linuxdeploy prepends `$APPDIR` entries.
#[cfg(target_os = "linux")]
const APPIMAGE_LIST_KEYS: &[&str] = &[
    "LD_LIBRARY_PATH",
    "PATH",
    "XDG_DATA_DIRS",
    "XDG_CONFIG_DIRS",
    "GSETTINGS_SCHEMA_DIR",
    "GTK_PATH",
    "GI_TYPELIB_PATH",
    "GIO_EXTRA_MODULES",
    "GST_PLUGIN_PATH",
    "GST_PLUGIN_PATH_1_0",
    "GST_PLUGIN_SYSTEM_PATH",
    "GST_PLUGIN_SYSTEM_PATH_1_0",
    "QT_PLUGIN_PATH",
    "PYTHONPATH",
    "PERLLIB",
];

#[cfg(target_os = "linux")]
fn key_matches_any(key: &OsStr, list: &[&str]) -> bool {
    key.to_str().map(|s| list.contains(&s)).unwrap_or(false)
}

/// Strips AppImage mount-specific entries (such as Ubuntu 22.04 bundled `LD_LIBRARY_PATH`)
/// from an environment snapshot when `APPDIR` or `APPIMAGE` is active.
/// Returns `None` outside an AppImage (zero-cost no-op).
#[cfg(target_os = "linux")]
pub fn sanitize_appimage_env_if_active(
    vars: Vec<(OsString, OsString)>,
) -> Option<Vec<(OsString, OsString)>> {
    let appdir_opt = vars
        .iter()
        .find(|(k, _)| k == OsStr::new("APPDIR"))
        .map(|(_, v)| v.clone())
        .filter(|v| !v.is_empty());
    let has_appimage = vars
        .iter()
        .any(|(k, v)| k == OsStr::new("APPIMAGE") && !v.is_empty());

    if appdir_opt.is_none() && !has_appimage {
        return None;
    }

    let appdir_path = appdir_opt.as_deref().map(Path::new);
    let mut cleaned = Vec::with_capacity(vars.len());

    for (key, val) in vars {
        if key_matches_any(&key, APPIMAGE_DROP_KEYS) {
            continue;
        }

        if let Some(appdir) = appdir_path {
            if key_matches_any(&key, APPIMAGE_PREFIXED_SINGLE_KEYS)
                && Path::new(&val).starts_with(appdir)
            {
                continue;
            }

            if key_matches_any(&key, APPIMAGE_LIST_KEYS) {
                let kept: Vec<_> = std::env::split_paths(&val)
                    .filter(|entry| !entry.as_os_str().is_empty() && !entry.starts_with(appdir))
                    .collect();
                if kept.is_empty() {
                    // Drop completely rather than exporting an empty `LD_LIBRARY_PATH=""`.
                    continue;
                }
                if let Ok(joined) = std::env::join_paths(&kept) {
                    cleaned.push((key, joined));
                    continue;
                }
            }
        }

        cleaned.push((key, val));
    }

    Some(cleaned)
}

/// Returns `true` on Linux when `path` resides inside the active `$APPDIR` mount
/// (e.g., an extracted AppDir fallback binary that still depends on its bundled libraries).
pub fn is_path_inside_current_appdir(path: &Path) -> bool {
    #[cfg(target_os = "linux")]
    {
        if let Some(appdir) = std::env::var_os("APPDIR").filter(|v| !v.is_empty()) {
            return path.starts_with(Path::new(&appdir));
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = path;
    false
}

/// Builds a `Command` sanitized for executing host binaries or launching a fresh AppImage
/// when the current process is running inside a Linux AppImage FUSE mount.
#[cfg(target_os = "linux")]
pub fn host_command<S: AsRef<OsStr>>(program: S) -> Command {
    let mut cmd = Command::new(program);
    if let Some(clean) = sanitize_appimage_env_if_active(std::env::vars_os().collect()) {
        cmd.env_clear();
        cmd.envs(clean);
    }
    cmd
}

#[cfg(not(target_os = "linux"))]
pub fn host_command<S: AsRef<OsStr>>(program: S) -> Command {
    Command::new(program)
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    fn pairs(items: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        items
            .iter()
            .map(|(k, v)| (OsString::from(k), OsString::from(v)))
            .collect()
    }

    fn find_val<'a>(vars: &'a [(OsString, OsString)], key: &str) -> Option<&'a str> {
        vars.iter()
            .find(|(k, _)| k == OsStr::new(key))
            .and_then(|(_, v)| v.to_str())
    }

    #[test]
    fn returns_none_outside_appimage() {
        let input = pairs(&[
            ("PATH", "/usr/local/bin:/usr/bin"),
            ("LD_LIBRARY_PATH", "/opt/custom/lib"),
            ("DISPLAY", ":0"),
        ]);
        assert!(sanitize_appimage_env_if_active(input).is_none());
    }

    #[test]
    fn strips_appimage_mount_vars_and_preserves_host_and_fuseless_env() {
        let input = pairs(&[
            ("APPDIR", "/tmp/.mount_frostePbhnBJ"),
            (
                "APPIMAGE",
                "/home/gundam/tools/frosted/versions/Frosted_0.1.0.1_amd64.AppImage",
            ),
            ("ARGV0", "/home/gundam/tools/frosted/frosted"),
            ("OWD", "/home/gundam"),
            ("APPIMAGE_EXTRACT_AND_RUN", "1"),
            (
                "LD_LIBRARY_PATH",
                "/tmp/.mount_frostePbhnBJ/usr/lib/:/tmp/.mount_frostePbhnBJ/lib/:",
            ),
            (
                "PATH",
                "/tmp/.mount_frostePbhnBJ/usr/bin/:/usr/local/bin:/usr/bin:/bin",
            ),
            (
                "XDG_DATA_DIRS",
                "/tmp/.mount_frostePbhnBJ/usr/share/:/tmp/.mount_frostePbhnBJ/usr/share:/usr/share:/usr/local/share/",
            ),
            (
                "XDG_CONFIG_DIRS",
                "/tmp/.mount_frostePbhnBJ/etc/xdg:/etc/xdg",
            ),
            (
                "GSETTINGS_SCHEMA_DIR",
                "/tmp/.mount_frostePbhnBJ/usr/share/glib-2.0/schemas/:/tmp/.mount_frostePbhnBJ//usr/share/glib-2.0/schemas",
            ),
            (
                "GDK_PIXBUF_MODULE_FILE",
                "/tmp/.mount_frostePbhnBJ//usr/lib/gdk-pixbuf-2.0/2.10.0/loaders.cache",
            ),
            (
                "GDK_PIXBUF_MODULEDIR",
                "/tmp/.mount_frostePbhnBJ/usr/lib/gdk-pixbuf-2.0/2.10.0/loaders",
            ),
            ("GTK_PATH", "/tmp/.mount_frostePbhnBJ//usr/lib/gtk-3.0"),
            ("GTK_DATA_PREFIX", "/tmp/.mount_frostePbhnBJ"),
            ("GIO_MODULE_DIR", "/tmp/.mount_frostePbhnBJ//usr/lib/gio/modules"),
            ("GIO_EXTRA_MODULES", "/tmp/.mount_frostePbhnBJ/usr/lib/gio/modules"),
            ("GI_TYPELIB_PATH", "/tmp/.mount_frostePbhnBJ//usr/lib/girepository-1.0"),
            ("GST_PLUGIN_SYSTEM_PATH_1_0", "/tmp/.mount_frostePbhnBJ/usr/lib/gstreamer-1.0:"),
            ("GST_PLUGIN_SCANNER", "/tmp/.mount_frostePbhnBJ/usr/lib/gstreamer-1.0/gst-plugin-scanner"),
            ("QT_PLUGIN_PATH", "/tmp/.mount_frostePbhnBJ/usr/lib/qt5/plugins/:"),
            ("PYTHONPATH", "/tmp/.mount_frostePbhnBJ/usr/share/pyshared/:"),
            ("PYTHONHOME", "/tmp/.mount_frostePbhnBJ/usr"),
            ("PERLLIB", "/tmp/.mount_frostePbhnBJ/usr/share/perl5"),
            ("DISPLAY", ":0"),
            ("WAYLAND_DISPLAY", "wayland-0"),
            ("XDG_RUNTIME_DIR", "/run/user/1000"),
            ("DBUS_SESSION_BUS_ADDRESS", "unix:path=/run/user/1000/bus"),
        ]);

        let out = sanitize_appimage_env_if_active(input).expect("should sanitize");

        for dropped in [
            "APPDIR",
            "APPIMAGE",
            "ARGV0",
            "OWD",
            "LD_LIBRARY_PATH",
            "GSETTINGS_SCHEMA_DIR",
            "GDK_PIXBUF_MODULE_FILE",
            "GDK_PIXBUF_MODULEDIR",
            "GTK_PATH",
            "GTK_DATA_PREFIX",
            "GIO_MODULE_DIR",
            "GIO_EXTRA_MODULES",
            "GI_TYPELIB_PATH",
            "GST_PLUGIN_SYSTEM_PATH_1_0",
            "GST_PLUGIN_SCANNER",
            "QT_PLUGIN_PATH",
            "PYTHONPATH",
            "PYTHONHOME",
            "PERLLIB",
        ] {
            assert!(
                find_val(&out, dropped).is_none(),
                "expected {dropped} to be dropped, got {:?}",
                find_val(&out, dropped)
            );
        }

        assert_eq!(find_val(&out, "APPIMAGE_EXTRACT_AND_RUN"), Some("1"));
        assert_eq!(find_val(&out, "PATH"), Some("/usr/local/bin:/usr/bin:/bin"));
        assert_eq!(
            find_val(&out, "XDG_DATA_DIRS"),
            Some("/usr/share:/usr/local/share/")
        );
        assert_eq!(find_val(&out, "XDG_CONFIG_DIRS"), Some("/etc/xdg"));
        assert_eq!(find_val(&out, "DISPLAY"), Some(":0"));
        assert_eq!(find_val(&out, "WAYLAND_DISPLAY"), Some("wayland-0"));
        assert_eq!(find_val(&out, "XDG_RUNTIME_DIR"), Some("/run/user/1000"));
        assert_eq!(
            find_val(&out, "DBUS_SESSION_BUS_ADDRESS"),
            Some("unix:path=/run/user/1000/bus")
        );
    }

    #[test]
    fn filters_mixed_colon_lists_without_dropping_host_entries() {
        let input = pairs(&[
            ("APPDIR", "/tmp/.mount_frosteABC"),
            (
                "LD_LIBRARY_PATH",
                "/tmp/.mount_frosteABC/usr/lib:/opt/user/lib:/tmp/.mount_frosteABC2/lib",
            ),
            (
                "GTK_PATH",
                "/tmp/.mount_frosteABC//usr/lib/gtk-3.0:/opt/custom/gtk-3.0",
            ),
            (
                "GI_TYPELIB_PATH",
                "/usr/lib/girepository-1.0:/tmp/.mount_frosteABC/usr/lib/girepository-1.0",
            ),
        ]);

        let out = sanitize_appimage_env_if_active(input).expect("should sanitize");
        assert_eq!(
            find_val(&out, "LD_LIBRARY_PATH"),
            Some("/opt/user/lib:/tmp/.mount_frosteABC2/lib")
        );
        assert_eq!(find_val(&out, "GTK_PATH"), Some("/opt/custom/gtk-3.0"));
        assert_eq!(
            find_val(&out, "GI_TYPELIB_PATH"),
            Some("/usr/lib/girepository-1.0")
        );
    }
}
