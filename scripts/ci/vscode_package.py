"""Package the declarative local editor extension without Node or network access."""
import json
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

ROOT = Path(__file__).resolve().parents[2]
EXTENSION = Path("tooling/vscode/absoluta-language")
VSIX = "absoluta-language.vsix"
ICON = "absoluta-file.ico"
FILES = ("package.json", "icons/absoluta.png", "icons/absoluta-file.png")


def build_vsix(root, output):
    source = root / EXTENSION
    package = json.loads((source / "package.json").read_text("utf-8"))
    # This release ships language recognition and icons only, not executable code.
    assert not any(key in package for key in (
        "main", "browser", "activationEvents", "extensionDependencies",
        "extensionPack", "scripts", "dependencies"))
    assert package["publisher"] == "absoluta-local" and package["name"] == "absoluta-language"
    assert package["contributes"]["languages"][0]["icon"] == {
        "light": "./icons/absoluta-file.png", "dark": "./icons/absoluta-file.png"}
    identity = " ".join(f"{k}={quoteattr(package[v])}" for k, v in (
        ("Id", "name"), ("Version", "version"), ("Publisher", "publisher")))
    manifest = f"""<?xml version="1.0" encoding="UTF-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">
  <Metadata>
    <Identity {identity} Language="en-US"/>
    <DisplayName>{escape(package["displayName"])}</DisplayName>
    <Description xml:space="preserve">{escape(package["description"])}</Description>
    <Categories>Programming Languages</Categories>
    <Icon>extension/icons/absoluta.png</Icon>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value={quoteattr(package["engines"]["vscode"])}/>
      <Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="ui"/>
    </Properties>
  </Metadata>
  <Installation><InstallationTarget Id="Microsoft.VisualStudio.Code"/></Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Icons.Default" Path="extension/icons/absoluta.png" Addressable="true"/>
    <Asset Type="Microsoft.VisualStudio.Services.Content.License" Path="extension/LICENSE-MIT" Addressable="true"/>
  </Assets>
</PackageManifest>
"""
    types = """<?xml version="1.0" encoding="UTF-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension="vsixmanifest" ContentType="text/xml"/>
  <Default Extension="json" ContentType="application/json"/>
  <Default Extension="png" ContentType="image/png"/>
  <Override PartName="/extension/LICENSE-MIT" ContentType="text/plain"/>
  <Override PartName="/extension/LICENSE-APACHE" ContentType="text/plain"/>
</Types>
"""
    with ZipFile(output, "x") as z:
        def add(name, data):
            # Stable timestamps and ordering across builds.
            z.writestr(ZipInfo(name), data, compress_type=ZIP_DEFLATED)

        add("[Content_Types].xml", types)
        add("extension.vsixmanifest", manifest)
        for name in FILES:
            add("extension/" + name, (source / name).read_bytes())
        for name in ("LICENSE-MIT", "LICENSE-APACHE"):
            add("extension/" + name, (root / name).read_bytes())
    with ZipFile(output) as z:
        if z.testzip() is not None:
            raise ValueError("VSIX integrity check failed")


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    build_vsix(ROOT, parser.parse_args().output)
