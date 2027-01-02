import hashlib
import json
import os
from pathlib import Path
import tempfile
import unittest
import zipfile

from distribution import extract_verified, sha
from vscode_package import EXTENSION, VSIX, ICON


class DistributionTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.addCleanup(self.temp.cleanup)

    def archive(self, extra=None, commit="abc", platform="linux-x86_64", mode="standard"):
        path = self.root / "package.zip"
        binary = b"fixture executable"
        assets = {VSIX: b"fixture vsix", (EXTENSION / "icons/absoluta-file.png").as_posix(): b"fixture png"}
        binary_name = "absoluta.exe" if platform.startswith("windows") else "absoluta"
        if binary_name.endswith(".exe"):
            assets[ICON] = b"fixture ico"
        info = {"asset_sha256": {name: hashlib.sha256(data).hexdigest() for name, data in assets.items()},
                "mode": mode, "commit": commit, "platform": platform,
                "binary_sha256": hashlib.sha256(binary).hexdigest()}
        members = {binary_name: binary, "BUILD.json": json.dumps(info),
                   "LICENSE-MIT": "MIT", "LICENSE-APACHE": "Apache",
                   "THIRD-PARTY.json": "[]", "ABSOLUTA_MANUAL.html": "<html>"}
        members.update(assets)
        members.update(extra or {})
        with zipfile.ZipFile(path, "w") as z:
            for name, data in members.items():
                z.writestr(name, data)
        path.with_suffix(".zip.sha256").write_text(sha(path) + "  package.zip\n", encoding="ascii")
        return path

    def test_valid_and_executable(self):
        binary = extract_verified(self.archive(), self.root / "payload", "standard", "abc")
        self.assertEqual(binary.read_bytes(), b"fixture executable")
        # Windows does not expose POSIX executable mode bits for extensionless files.
        # Keep the permission assertion on POSIX, and verify content on both hosts.
        if os.name == "posix":
            self.assertTrue(binary.stat().st_mode & 0o111)

    def test_valid_windows_payload(self):
        binary = extract_verified(self.archive(platform="windows-x86_64"),
                                  self.root / "payload", "standard", "abc")
        self.assertEqual(binary.name, "absoluta.exe")
        self.assertEqual(binary.read_bytes(), b"fixture executable")
        self.assertEqual((binary.parent / ICON).read_bytes(), b"fixture ico")
        self.assertEqual((binary.parent / VSIX).read_bytes(), b"fixture vsix")

    def test_wrong_provenance(self):
        with self.assertRaisesRegex(ValueError, "provenance"):
            extract_verified(self.archive(commit="other"), self.root / "payload", "standard", "abc")

    def test_traversal(self):
        with self.assertRaisesRegex(ValueError, "unsafe"):
            extract_verified(self.archive({"../escape": "test"}), self.root / "payload", "standard", "abc")

    def test_duplicate_case(self):
        with self.assertRaisesRegex(ValueError, "ambiguous"):
            extract_verified(self.archive({"ABSOLUTA": "test"}), self.root / "payload", "standard", "abc")

    def test_modified_binary(self):
        with self.assertRaisesRegex(ValueError, "binary checksum"):
            extract_verified(self.archive({"absoluta": "tampered"}), self.root / "payload", "standard", "abc")

    def test_modified_editor_package(self):
        with self.assertRaisesRegex(ValueError, "asset checksum"):
            extract_verified(self.archive({VSIX: "tampered"}), self.root / "payload", "standard", "abc")

    def test_local_backend_is_never_mixed_into_cli_package(self):
        for mode in ("standard", "experimental"):
            for platform in ("linux-x86_64", "windows-x86_64"):
                for name in ("domain_http", "nested/DOMAIN_HTTP.EXE", "OPERACAO.md",
                             "absoluta-loopback-fixture-linux-x86_64.zip"):
                    with self.subTest(mode=mode, platform=platform, name=name):
                        archive = self.archive({name: "fixture"}, platform=platform, mode=mode)
                        target = self.root / "payload"
                        with self.assertRaisesRegex(ValueError, "local operator candidate"):
                            extract_verified(archive, target, mode, "abc")
                        self.assertFalse(target.exists())

    def test_bad_checksum(self):
        archive = self.archive()
        archive.with_suffix(".zip.sha256").write_text("0  package.zip", encoding="ascii")
        with self.assertRaisesRegex(ValueError, "archive checksum"):
            extract_verified(archive, self.root / "payload", "standard", "abc")


if __name__ == "__main__":
    unittest.main()
