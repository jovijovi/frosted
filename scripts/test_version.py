import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

# Support both `python3 -m unittest discover -s scripts` and direct `python3 scripts/test_version.py`.
REPO_ROOT = Path(__file__).resolve().parent.parent
if str(REPO_ROOT) not in sys.path:
    sys.path.insert(0, str(REPO_ROOT))

from scripts.version import (  # noqa: E402
    BumpKind,
    FourPartVersion,
    check_manifests,
    create_release_tag,
    main,
    rename_release_assets,
)


def make_fixture_repo(root: Path, full_version: str = "0.1.0.0") -> None:
    ver = FourPartVersion.parse(full_version)
    (root / "VERSION").write_text(f"{ver.full}\n", encoding="utf-8", newline="\n")
    (root / "package.json").write_text(
        json.dumps({"name": "frosted", "version": ver.semver}, indent=2) + "\n",
        encoding="utf-8",
        newline="\n",
    )
    tauri_dir = root / "src-tauri"
    tauri_dir.mkdir(parents=True, exist_ok=True)
    (tauri_dir / "tauri.conf.json").write_text(
        json.dumps(
            {
                "productName": "Frosted",
                "version": ver.semver,
                "bundle": {
                    "macOS": {"minimumSystemVersion": "11.0", "bundleVersion": str(ver.build)},
                    "windows": {"wix": {"version": ver.full}},
                },
            },
            indent=2,
        )
        + "\n",
        encoding="utf-8",
        newline="\n",
    )
    (tauri_dir / "Cargo.toml").write_text(
        f'[package]\nname = "frosted"\nversion = "{ver.semver}"\nedition = "2021"\n\n'
        '[dependencies]\nserde = { version = "1", features = ["derive"] }\n',
        encoding="utf-8",
        newline="\n",
    )
    (tauri_dir / "Cargo.lock").write_text(
        '[[package]]\nname = "anyhow"\nversion = "1.0.105"\n\n'
        f'[[package]]\nname = "frosted"\nversion = "{ver.semver}"\n',
        encoding="utf-8",
        newline="\n",
    )


def init_git_repo(root: Path, branch: str = "main") -> None:
    subprocess.check_call(
        ["git", "-C", str(root), "init", "-b", branch],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    subprocess.check_call(["git", "-C", str(root), "config", "user.name", "tester"])
    subprocess.check_call(["git", "-C", str(root), "config", "user.email", "tester@example.com"])
    subprocess.check_call(["git", "-C", str(root), "add", "."])
    subprocess.check_call(
        ["git", "-C", str(root), "commit", "-m", "init"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )


class FourPartVersionTests(unittest.TestCase):
    def test_parse_and_msi_limits(self) -> None:
        v = FourPartVersion.parse("0.1.0.21\n")
        self.assertEqual((v.major, v.minor, v.patch, v.build), (0, 1, 0, 21))
        self.assertEqual(v.semver, "0.1.0")
        self.assertEqual(v.full, "0.1.0.21")
        self.assertEqual(v.tag, "v0.1.0.21")

        for bad in [
            "0.1.0",
            "0.1.0.1.2",
            "01.0.0.1",
            "256.0.0.1",
            "0.256.0.1",
            "0.1.65536.1",
            "0.1.0.65536",
            "0.1.0+1",
        ]:
            with self.assertRaises(ValueError, msg=f"expected failure for {bad}"):
                FourPartVersion.parse(bad)

    def test_bump_modes_increment_build_monotonically(self) -> None:
        v0 = FourPartVersion.parse("0.1.0.0")
        v1 = v0.bump(BumpKind.BUILD)
        self.assertEqual(v1.full, "0.1.0.1")
        v2 = v1.bump(BumpKind.PATCH)
        self.assertEqual(v2.full, "0.1.1.2")
        v3 = v2.bump(BumpKind.MINOR)
        self.assertEqual(v3.full, "0.2.0.3")
        v4 = v3.bump(BumpKind.MAJOR)
        self.assertEqual(v4.full, "1.0.0.4")
        v5 = v4.bump(BumpKind.PATCH, build_override=100)
        self.assertEqual(v5.full, "1.0.1.100")

    def test_sync_and_check_manifests_round_trip_and_null_safety(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_fixture_repo(root, "0.1.0.0")
            self.assertEqual(check_manifests(root), [])

            rc = main(["--root", str(root), "bump", "minor"])
            self.assertEqual(rc, 0)
            self.assertEqual(check_manifests(root, expected_tag="refs/tags/v0.2.0.1"), [])
            self.assertNotEqual(check_manifests(root, expected_tag="v0.2.0.2"), [])

            # Ensure Cargo.toml dependency versions and unrelated Cargo.lock entries stayed untouched.
            cargo_toml = (root / "src-tauri" / "Cargo.toml").read_text(encoding="utf-8")
            self.assertIn('serde = { version = "1"', cargo_toml)
            cargo_lock = (root / "src-tauri" / "Cargo.lock").read_text(encoding="utf-8")
            self.assertIn('name = "anyhow"\nversion = "1.0.105"', cargo_lock)
            self.assertIn('name = "frosted"\nversion = "0.2.0"', cargo_lock)

            # JSON null sections must produce clean check errors (not AttributeError) and sync must repair them.
            tauri_path = root / "src-tauri" / "tauri.conf.json"
            tauri_data = json.loads(tauri_path.read_text(encoding="utf-8"))
            tauri_data["bundle"] = None
            tauri_path.write_text(json.dumps(tauri_data), encoding="utf-8")
            self.assertEqual(len(check_manifests(root)), 2)
            self.assertEqual(main(["--root", str(root), "sync"]), 0)
            self.assertEqual(check_manifests(root), [])

            # Missing frosted entry in Cargo.lock must be caught by check.
            (root / "src-tauri" / "Cargo.lock").write_text(
                '[[package]]\nname = "anyhow"\nversion = "1.0.105"\n', encoding="utf-8"
            )
            errs = check_manifests(root)
            self.assertEqual(len(errs), 1)
            self.assertIn("Cargo.lock", errs[0])

    def test_rename_release_assets_is_idempotent_and_rejects_unmatched(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            ver = FourPartVersion.parse("0.1.0.1")
            assets = [
                "Frosted_0.1.0_amd64.AppImage",
                "Frosted_0.1.0_universal.dmg",
                "Frosted_0.1.0_x64-setup.exe",
                "Frosted_0.1.0_x64_en-US.msi",
            ]
            for name in assets:
                (root / name).write_bytes(b"bin")

            renamed = rename_release_assets(root, ver)
            self.assertEqual(len(renamed), 4)
            names = sorted(p.name for p in root.iterdir())
            self.assertEqual(
                names,
                [
                    "Frosted_0.1.0.1_amd64.AppImage",
                    "Frosted_0.1.0.1_universal.dmg",
                    "Frosted_0.1.0.1_x64-setup.exe",
                    "Frosted_0.1.0.1_x64_en-US.msi",
                ],
            )
            # Second call is a clean no-op.
            self.assertEqual(rename_release_assets(root, ver), [])

            # Unexpected filename without version token must raise loudly.
            (root / "mystery.bin").write_bytes(b"bin")
            with self.assertRaises(RuntimeError):
                rename_release_assets(root, ver)

    def test_create_release_tag_guards_and_creation(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            make_fixture_repo(root, "0.1.0.0")
            init_git_repo(root, branch="main")

            # Placeholder 0.1.0.0 must be refused.
            with self.assertRaises(RuntimeError):
                create_release_tag(root, push=False)

            # Bump to 0.1.0.1; dirty tree must be refused until committed.
            self.assertEqual(main(["--root", str(root), "bump", "build"]), 0)
            with self.assertRaises(RuntimeError):
                create_release_tag(root, push=False)

            subprocess.check_call(["git", "-C", str(root), "add", "."])
            subprocess.check_call(
                ["git", "-C", str(root), "commit", "-m", "chore: bump to 0.1.0.1"],
                stdout=subprocess.DEVNULL,
                stderr=subprocess.DEVNULL,
            )

            # Clean main succeeds and creates annotated tag v0.1.0.1.
            ver = create_release_tag(root, push=False)
            self.assertEqual(ver.tag, "v0.1.0.1")
            tags = subprocess.check_output(
                ["git", "-C", str(root), "tag", "--list"], text=True
            ).splitlines()
            self.assertEqual(tags, ["v0.1.0.1"])

            # Duplicate tag must be refused.
            with self.assertRaises(RuntimeError):
                create_release_tag(root, push=False)


if __name__ == "__main__":
    unittest.main()
