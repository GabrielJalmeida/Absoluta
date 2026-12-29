import json
from pathlib import Path
import tempfile
import unittest
from xml.etree import ElementTree as ET
from zipfile import ZipFile

from vscode_package import build_vsix, ROOT, EXTENSION, FILES

NS = {"v": "http://schemas.microsoft.com/developer/vsx-schema/2011"}


class EditorPackageTests(unittest.TestCase):
    def test_declarative_package_and_icons(self):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "extension.vsix"
            second = Path(directory) / "second.vsix"
            build_vsix(ROOT, output)
            build_vsix(ROOT, second)
            self.assertEqual(output.read_bytes(), second.read_bytes())
            with ZipFile(output) as z:
                self.assertIsNone(z.testzip())
                self.assertEqual(set(z.namelist()), {
                    "[Content_Types].xml", "extension.vsixmanifest",
                    "extension/LICENSE-MIT", "extension/LICENSE-APACHE",
                    *("extension/" + name for name in FILES),
                })
                ET.fromstring(z.read("[Content_Types].xml"))
                manifest = ET.fromstring(z.read("extension.vsixmanifest"))
                package = json.loads(z.read("extension/package.json"))
                identity = manifest.find("v:Metadata/v:Identity", NS)
                self.assertEqual(identity.get("Version"), package["version"])
                self.assertEqual(identity.get("Id"), package["name"])
                self.assertEqual(identity.get("Publisher"), package["publisher"])
                for asset in manifest.findall("v:Assets/v:Asset", NS):
                    self.assertIn(asset.get("Path"), z.namelist())
                language = package["contributes"]["languages"][0]
                self.assertEqual(language["extensions"], [".abs"])
                self.assertEqual(language["icon"]["light"], language["icon"]["dark"])
                self.assertNotEqual(language["icon"]["light"].removeprefix("./"), package["icon"])
                for name in FILES:
                    self.assertEqual(z.read("extension/" + name),
                                     (ROOT / EXTENSION / name).read_bytes())
                png = z.read("extension/" + language["icon"]["light"].removeprefix("./"))
                self.assertEqual(png[:8], b"\x89PNG\r\n\x1a\n")
                self.assertEqual(png[25], 6)  # RGBA, with alpha channel
                ico = (ROOT / "packaging/windows/absoluta-file.ico").read_bytes()
                self.assertEqual(ico[:6], b"\x00\x00\x01\x00\x07\x00")


if __name__ == "__main__":
    unittest.main()
