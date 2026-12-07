use std::fs;
use std::path::PathBuf;

fn parse_strict_component(part: &str, max: u32, label: &str, full: &str) -> u32 {
    assert!(
        !part.is_empty()
            && part.bytes().all(|b| b.is_ascii_digit())
            && (part.len() == 1 || !part.starts_with('0')),
        "VERSION '{full}' has invalid {label} component '{part}' (digits only, no leading zeros)"
    );
    let value: u32 = part
        .parse()
        .unwrap_or_else(|_| panic!("VERSION '{full}' {label} overflows u32"));
    assert!(
        value <= max,
        "VERSION '{full}' {label} must be <= {max} (Windows MSI limit), got {value}"
    );
    value
}

fn main() {
    let manifest_dir =
        PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let version_path = manifest_dir.join("..").join("VERSION");
    println!("cargo:rerun-if-changed={}", version_path.display());

    let raw = fs::read_to_string(&version_path).unwrap_or_else(|e| {
        panic!(
            "failed to read root VERSION file at {}: {e}",
            version_path.display()
        )
    });
    let full = raw.trim();
    let parts: Vec<&str> = full.split('.').collect();
    assert!(
        parts.len() == 4,
        "VERSION must be four dot-separated non-negative integers (x.y.z.build), got '{full}'"
    );

    let major = parse_strict_component(parts[0], 255, "major", full);
    let minor = parse_strict_component(parts[1], 255, "minor", full);
    let patch = parse_strict_component(parts[2], 65535, "patch", full);
    let _build = parse_strict_component(parts[3], 65535, "build", full);

    let pkg_version = std::env::var("CARGO_PKG_VERSION").expect("CARGO_PKG_VERSION");
    let semver_prefix = format!("{major}.{minor}.{patch}");
    assert!(
        semver_prefix == pkg_version,
        "VERSION '{full}' (semver '{semver_prefix}') is out of sync with Cargo.toml '{pkg_version}'. Run 'pnpm version:sync'."
    );

    println!("cargo:rustc-env=FROSTED_FULL_VERSION={full}");

    tauri_build::build()
}
