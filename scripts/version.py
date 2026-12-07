#!/usr/bin/env python3
"""Four-part version manager (`x.y.z.build`) for Frosted.

Single source of truth is the root `VERSION` file (`MAJOR.MINOR.PATCH.BUILD`).
Syncs SemVer (`x.y.z`) to `package.json`, `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`,
and `src-tauri/tauri.conf.json`, while writing platform-native build identifiers to
macOS `bundle.macOS.bundleVersion` and Windows `bundle.windows.wix.version`.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from dataclasses import dataclass
from enum import Enum
from pathlib import Path
from typing import Any

PACKAGE_NAME = "frosted"
PLACEHOLDER_VERSION = "0.1.0.0"
VERSION_RE = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")
CARGO_VERSION_LINE_RE = re.compile(r'^(version\s*=\s*")([^"]+)(".*)$')


class BumpKind(str, Enum):
    BUILD = "build"
    PATCH = "patch"
    MINOR = "minor"
    MAJOR = "major"


@dataclass(frozen=True)
class FourPartVersion:
    major: int
    minor: int
    patch: int
    build: int

    def __post_init__(self) -> None:
        if not (0 <= self.major <= 255):
            raise ValueError(f"major must be 0..255 (Windows MSI limit), got {self.major}")
        if not (0 <= self.minor <= 255):
            raise ValueError(f"minor must be 0..255 (Windows MSI limit), got {self.minor}")
        if not (0 <= self.patch <= 65535):
            raise ValueError(f"patch must be 0..65535 (Windows MSI limit), got {self.patch}")
        if not (0 <= self.build <= 65535):
            raise ValueError(f"build must be 0..65535 (Windows MSI limit), got {self.build}")

    @classmethod
    def parse(cls, raw: str) -> FourPartVersion:
        text = raw.strip()
        m = VERSION_RE.match(text)
        if not m:
            raise ValueError(
                f"invalid version '{text}': expected four non-negative integers x.y.z.build (e.g. 0.1.0.1)"
            )
        return cls(
            major=int(m.group(1)),
            minor=int(m.group(2)),
            patch=int(m.group(3)),
            build=int(m.group(4)),
        )

    @property
    def semver(self) -> str:
        return f"{self.major}.{self.minor}.{self.patch}"

    @property
    def full(self) -> str:
        return f"{self.major}.{self.minor}.{self.patch}.{self.build}"

    @property
    def tag(self) -> str:
        return f"v{self.full}"

    def bump(self, kind: BumpKind, build_override: int | None = None) -> FourPartVersion:
        next_build = self.build + 1 if build_override is None else build_override
        if kind is BumpKind.BUILD:
            return FourPartVersion(self.major, self.minor, self.patch, next_build)
        if kind is BumpKind.PATCH:
            return FourPartVersion(self.major, self.minor, self.patch + 1, next_build)
        if kind is BumpKind.MINOR:
            return FourPartVersion(self.major, self.minor + 1, 0, next_build)
        if kind is BumpKind.MAJOR:
            return FourPartVersion(self.major + 1, 0, 0, next_build)
        raise ValueError(f"unsupported bump kind '{kind}'")


def default_repo_root() -> Path:
    return Path(__file__).resolve().parent.parent


def _write_lf(path: Path, text: str) -> None:
    path.write_text(text, encoding="utf-8", newline="\n")


def _nested_get(data: dict[str, Any], *keys: str) -> Any:
    cur: Any = data
    for key in keys:
        if not isinstance(cur, dict):
            return None
        cur = cur.get(key)
    return cur


def _ensure_dict(parent: dict[str, Any], key: str) -> dict[str, Any]:
    val = parent.get(key)
    if not isinstance(val, dict):
        val = {}
        parent[key] = val
    return val


def read_version_file(root: Path) -> FourPartVersion:
    path = root / "VERSION"
    if not path.is_file():
        raise FileNotFoundError(f"VERSION file not found at {path}")
    return FourPartVersion.parse(path.read_text(encoding="utf-8"))


def write_version_file(root: Path, ver: FourPartVersion) -> None:
    _write_lf(root / "VERSION", f"{ver.full}\n")


def _scan_toml_section_version(
    content: str,
    *,
    section_header: str,
    required_entry: str | None = None,
    new_version: str | None = None,
) -> tuple[str | None, str]:
    """Reads or updates the first `version = "..."` line inside a matching TOML block."""
    lines = content.splitlines(keepends=True)
    in_section = False
    matched_entry = required_entry is None
    found_version: str | None = None
    out: list[str] = []

    for line in lines:
        stripped = line.strip()
        if stripped.startswith("[") and stripped.endswith("]"):
            in_section = stripped == section_header
            matched_entry = required_entry is None
            out.append(line)
            continue

        if in_section and required_entry is not None and stripped == required_entry:
            matched_entry = True
            out.append(line)
            continue

        if in_section and matched_entry and found_version is None:
            m = CARGO_VERSION_LINE_RE.match(line.rstrip("\n"))
            if m:
                found_version = m.group(2)
                if new_version is not None:
                    eol = "\n" if line.endswith("\n") else ""
                    out.append(f"{m.group(1)}{new_version}{m.group(3)}{eol}")
                    continue
        out.append(line)

    return found_version, "".join(out)


def sync_manifests(root: Path, ver: FourPartVersion) -> None:
    write_version_file(root, ver)

    pkg_path = root / "package.json"
    pkg_data = json.loads(pkg_path.read_text(encoding="utf-8"))
    pkg_data["version"] = ver.semver
    _write_lf(pkg_path, json.dumps(pkg_data, indent=2, ensure_ascii=False) + "\n")

    tauri_path = root / "src-tauri" / "tauri.conf.json"
    tauri_data = json.loads(tauri_path.read_text(encoding="utf-8"))
    tauri_data["version"] = ver.semver
    bundle = _ensure_dict(tauri_data, "bundle")
    macos = _ensure_dict(bundle, "macOS")
    macos["bundleVersion"] = str(ver.build)
    windows = _ensure_dict(bundle, "windows")
    wix = _ensure_dict(windows, "wix")
    wix["version"] = ver.full
    _write_lf(tauri_path, json.dumps(tauri_data, indent=2, ensure_ascii=False) + "\n")

    cargo_toml_path = root / "src-tauri" / "Cargo.toml"
    found_toml, updated_toml = _scan_toml_section_version(
        cargo_toml_path.read_text(encoding="utf-8"),
        section_header="[package]",
        new_version=ver.semver,
    )
    if found_toml is None:
        raise ValueError("could not locate [package].version in src-tauri/Cargo.toml")
    _write_lf(cargo_toml_path, updated_toml)

    cargo_lock_path = root / "src-tauri" / "Cargo.lock"
    if cargo_lock_path.is_file():
        found_lock, updated_lock = _scan_toml_section_version(
            cargo_lock_path.read_text(encoding="utf-8"),
            section_header="[[package]]",
            required_entry=f'name = "{PACKAGE_NAME}"',
            new_version=ver.semver,
        )
        if found_lock is None:
            raise ValueError(
                f"could not locate [[package]] entry for '{PACKAGE_NAME}' in src-tauri/Cargo.lock"
            )
        _write_lf(cargo_lock_path, updated_lock)


def check_manifests(root: Path, expected_tag: str | None = None) -> list[str]:
    errors: list[str] = []
    try:
        ver = read_version_file(root)
    except Exception as exc:
        return [f"VERSION: {exc}"]

    if expected_tag is not None:
        normalized_tag = expected_tag.removeprefix("refs/tags/")
        if normalized_tag != ver.tag:
            errors.append(
                f"Git tag '{normalized_tag}' does not match VERSION '{ver.full}' (expected '{ver.tag}')"
            )

    pkg_data = json.loads((root / "package.json").read_text(encoding="utf-8"))
    if pkg_data.get("version") != ver.semver:
        errors.append(
            f"package.json version is '{pkg_data.get('version')}', expected '{ver.semver}'"
        )

    tauri_data = json.loads((root / "src-tauri" / "tauri.conf.json").read_text(encoding="utf-8"))
    if tauri_data.get("version") != ver.semver:
        errors.append(
            f"src-tauri/tauri.conf.json version is '{tauri_data.get('version')}', expected '{ver.semver}'"
        )
    mac_bv = _nested_get(tauri_data, "bundle", "macOS", "bundleVersion")
    if mac_bv != str(ver.build):
        errors.append(
            f"src-tauri/tauri.conf.json bundle.macOS.bundleVersion is '{mac_bv}', expected '{ver.build}'"
        )
    wix_ver = _nested_get(tauri_data, "bundle", "windows", "wix", "version")
    if wix_ver != ver.full:
        errors.append(
            f"src-tauri/tauri.conf.json bundle.windows.wix.version is '{wix_ver}', expected '{ver.full}'"
        )

    cargo_ver, _ = _scan_toml_section_version(
        (root / "src-tauri" / "Cargo.toml").read_text(encoding="utf-8"),
        section_header="[package]",
    )
    if cargo_ver != ver.semver:
        errors.append(
            f"src-tauri/Cargo.toml [package].version is '{cargo_ver}', expected '{ver.semver}'"
        )

    cargo_lock_path = root / "src-tauri" / "Cargo.lock"
    if cargo_lock_path.is_file():
        lock_ver, _ = _scan_toml_section_version(
            cargo_lock_path.read_text(encoding="utf-8"),
            section_header="[[package]]",
            required_entry=f'name = "{PACKAGE_NAME}"',
        )
        if lock_ver != ver.semver:
            errors.append(
                f"src-tauri/Cargo.lock {PACKAGE_NAME} version is '{lock_ver}', expected '{ver.semver}'"
            )

    return errors


def rename_release_assets(assets_dir: Path, ver: FourPartVersion) -> list[tuple[Path, Path]]:
    """Renames staged Tauri installer artifacts containing `_{x.y.z}_` to `_{x.y.z.build}_`.

    Raises RuntimeError if any staged file neither matches `_{x.y.z}_` nor already contains
    `_{x.y.z.build}_`, preventing silent unversioned filenames in a GitHub Release.
    """
    if not assets_dir.is_dir():
        raise FileNotFoundError(f"assets directory not found: {assets_dir}")

    renamed: list[tuple[Path, Path]] = []
    unmatched: list[str] = []
    needle = f"_{ver.semver}_"
    replacement = f"_{ver.full}_"

    for entry in sorted(assets_dir.rglob("*")):
        if not entry.is_file():
            continue
        if replacement in entry.name:
            continue
        if needle in entry.name:
            target = entry.with_name(entry.name.replace(needle, replacement, 1))
            entry.replace(target)
            renamed.append((entry, target))
        else:
            unmatched.append(entry.name)

    if unmatched:
        raise RuntimeError(
            f"staged asset(s) missing version token '{needle}' or '{replacement}': {', '.join(unmatched)}"
        )
    return renamed


def create_release_tag(root: Path, push: bool, allow_any_branch: bool = False) -> FourPartVersion:
    errors = check_manifests(root)
    if errors:
        raise RuntimeError("version check failed:\n- " + "\n- ".join(errors))

    ver = read_version_file(root)
    if ver.full == PLACEHOLDER_VERSION:
        raise RuntimeError(
            f"refusing to tag initial placeholder version '{ver.full}' "
            "(run 'version.py bump build|patch|minor|major' first)"
        )

    status = subprocess.check_output(
        ["git", "-C", str(root), "status", "--porcelain"], text=True
    ).strip()
    if status:
        raise RuntimeError("working tree is not clean; commit or stash changes before tagging")

    branch = subprocess.check_output(
        ["git", "-C", str(root), "rev-parse", "--abbrev-ref", "HEAD"], text=True
    ).strip()
    if not allow_any_branch and branch != "main":
        raise RuntimeError(
            f"current branch is '{branch}', expected 'main' (pass --allow-any-branch to override)"
        )

    existing_local = subprocess.check_output(
        ["git", "-C", str(root), "tag", "--list", ver.tag], text=True
    ).strip()
    if existing_local:
        raise RuntimeError(f"tag '{ver.tag}' already exists locally")

    subprocess.check_call(
        ["git", "-C", str(root), "tag", "-a", ver.tag, "-m", f"Release {ver.tag}"]
    )
    if push:
        subprocess.check_call(["git", "-C", str(root), "push", "origin", ver.tag])
    return ver


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Frosted four-part version manager (x.y.z.build)")
    parser.add_argument("--root", type=Path, default=default_repo_root(), help="Repository root path")
    sub = parser.add_subparsers(dest="command", required=True)

    p_bump = sub.add_parser("bump", help="Bump version and sync all manifests")
    p_bump.add_argument("kind", choices=[k.value for k in BumpKind])
    p_bump.add_argument("--build", type=int, default=None, help="Override next build integer")

    sub.add_parser("sync", help="Sync VERSION into all project manifests")

    p_check = sub.add_parser("check", help="Verify all project manifests match VERSION")
    p_check.add_argument("--tag", default=None, help="Verify Git tag matches VERSION (e.g. v0.1.0.1)")

    p_rename = sub.add_parser("rename-assets", help="Rename Tauri bundle artifacts to x.y.z.build")
    p_rename.add_argument("dir", type=Path, help="Directory containing built bundle files")

    p_tag = sub.add_parser("tag", help="Create annotated Git release tag vX.Y.Z.BUILD")
    p_tag.add_argument("--push", action="store_true", help="Push tag to origin immediately")
    p_tag.add_argument(
        "--allow-any-branch", action="store_true", help="Allow tagging off non-main branch"
    )

    args = parser.parse_args(argv)
    root: Path = args.root

    try:
        if args.command == "bump":
            current = read_version_file(root)
            nxt = current.bump(BumpKind(args.kind), build_override=args.build)
            sync_manifests(root, nxt)
            print(f"{current.full} -> {nxt.full} (tag: {nxt.tag})")
            return 0

        if args.command == "sync":
            ver = read_version_file(root)
            sync_manifests(root, ver)
            print(f"synced manifests to {ver.full}")
            return 0

        if args.command == "check":
            errors = check_manifests(root, expected_tag=args.tag)
            if errors:
                for err in errors:
                    print(f"error: {err}", file=sys.stderr)
                return 1
            ver = read_version_file(root)
            print(f"OK: all manifests match {ver.full}")
            return 0

        if args.command == "rename-assets":
            ver = read_version_file(root)
            renamed = rename_release_assets(args.dir, ver)
            for src, dst in renamed:
                print(f"renamed: {src.name} -> {dst.name}")
            return 0

        if args.command == "tag":
            ver = create_release_tag(root, push=args.push, allow_any_branch=args.allow_any_branch)
            action = "created and pushed" if args.push else "created"
            print(f"{action} tag {ver.tag}")
            return 0

    except Exception as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
