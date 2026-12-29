import hashlib
import json
from pathlib import Path
import tempfile
import unittest
import zipfile

from distribution import extract_verified, sha
from vscode_package import EXTENSION, VSIX


class DistributionTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.root = Path(self.temp.name)
        self.addCleanup(self.temp.cleanup)

    def archive(self, extra=None, commit="abc"):
        path = self.root / "package.zip"
        binary = b"fixture executable"
        assets = {VSIX: b"fixture vsix", (EXTENSION / "icons/absoluta-file.png").as_posix(): b"fixture png"}
        info = {"asset_sha256": {name: hashlib.sha256(data).hexdigest() for name, data in assets.items()},
                "mode": "standard", "commit": commit, "platform": "linux-x86_64",
                "binary_sha256": hashlib.sha256(binary).hexdigest()}
        members = {"absoluta": binary, "BUILD.json": json.dumps(info),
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
        self.assertTrue(binary.stat().st_mode & 0o111)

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

    def test_bad_checksum(self):
        archive = self.archive()
        archive.with_suffix(".zip.sha256").write_text("0  package.zip", encoding="ascii")
        with self.assertRaisesRegex(ValueError, "archive checksum"):
            extract_verified(archive, self.root / "payload", "standard", "abc")


if __name__ == "__main__":
    unittest.main()
