import pathlib
import tempfile
import unittest
import zipfile

from backend_local_package import (
    BINARY, LICENSE_FILES, RUNBOOK, pack, port_from_line, sha, verify_extract,
)

PLATFORM = "linux-x86_64"
COMMIT = "a" * 40


class LocalPackageTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = pathlib.Path(self.temp.name)
        self.payload = self.root / "payload"
        self.payload.mkdir()
        for name in (*LICENSE_FILES, RUNBOOK, BINARY[PLATFORM], "THIRD-PARTY.json"):
            (self.payload / name).write_text(name, encoding="utf-8")
        notice = self.payload / "third-party/rust-toolchain/TOOLCHAIN.txt"
        notice.parent.mkdir(parents=True)
        notice.write_text("synthetic notice", encoding="utf-8")
        self.archive = self.root / "fixture.zip"
        pack(self.payload, self.archive, PLATFORM, COMMIT, ["TOOLCHAIN.txt"])
        self.target = self.root / "extract"

    def verify(self, commit=COMMIT):
        return verify_extract(self.archive, self.target, PLATFORM, commit)

    def rewrite(self, change):
        with zipfile.ZipFile(self.archive) as z:
            files = [(n, z.read(n)) for n in z.namelist()]
        with zipfile.ZipFile(self.archive, "w") as z:
            for name, content in change(files):
                # Preserve invalid raw names instead of letting ZipInfo's
                # constructor canonicalize separators/NULs on this host.
                info = zipfile.ZipInfo('raw-name')
                info.filename = name
                z.writestr(info, content)
        self.archive.with_suffix(".zip.sha256").write_text(
            sha(self.archive) + "  " + self.archive.name + "\n", encoding="ascii")

    def test_verified_extraction(self):
        binary, info = self.verify()
        self.assertEqual(sha(binary), info["members"][binary.name])
        self.assertEqual(binary.parent, self.target)
        self.assertIn(RUNBOOK, info["members"])

    def test_checksum_rejection_before_extract(self):
        self.archive.with_suffix(".zip.sha256").write_text("0" * 64, encoding="ascii")
        with self.assertRaisesRegex(ValueError, "checksum"):
            self.verify()
        self.assertFalse(self.target.exists())

    def test_provenance_rejection(self):
        with self.assertRaisesRegex(ValueError, "provenance"):
            self.verify("b" * 40)

    def test_tamper_even_with_updated_archive_checksum(self):
        self.rewrite(lambda files: [(n, b"altered" if n == BINARY[PLATFORM] else c)
                                    for n, c in files])
        with self.assertRaisesRegex(ValueError, "member checksum"):
            self.verify()
        self.assertFalse(self.target.exists())

    def test_unlisted_file_rejection(self):
        self.rewrite(lambda files: files + [("extra.txt", b"x")])
        with self.assertRaisesRegex(ValueError, "membership"):
            self.verify()

    def test_unsafe_and_case_alias_rejection(self):
        original = self.archive.read_bytes()
        for name in ("../escape", "/absolute", "C:/drive", "x\\y", "build.JSON", "x/./y", "x\x00y"):
            with self.subTest(name=name):
                self.archive.write_bytes(original)
                self.rewrite(lambda files: files + [(name, b"x")])
                with self.assertRaisesRegex(ValueError, "unsafe|ambiguous"):
                    self.verify()
                self.assertFalse(self.target.exists())

    def test_existing_target_is_not_overwritten(self):
        self.target.mkdir()
        sentinel = self.target / "sentinel"
        sentinel.write_text("unchanged", encoding="utf-8")
        with self.assertRaises(FileExistsError):
            self.verify()
        self.assertEqual(sentinel.read_text(), "unchanged")

    def test_exact_loopback_readiness(self):
        self.assertEqual(port_from_line("Experimental Absoluta domain backend: http://127.0.0.1:49152\r\n"), 49152)
        for addr in ("0.0.0.0:1", "localhost:1", "127.0.0.1:0", "127.0.0.1:65536",
                     "127.0.0.1:1/path", "127.0.0.1:0123", "[::1]:1"):
            with self.subTest(addr=addr), self.assertRaises(ValueError):
                port_from_line("Experimental Absoluta domain backend: http://" + addr)


if __name__ == "__main__":
    unittest.main()
