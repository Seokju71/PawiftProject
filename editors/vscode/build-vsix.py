#!/usr/bin/env python3
"""Build a valid VS Code .vsix package for Pawift without external dependencies."""
import os
import zipfile

ROOT = os.path.dirname(os.path.abspath(__file__))
OUT_VSIX = os.path.join(ROOT, "pawift-0.1.0.vsix")

CONTENT_TYPES_XML = """<?xml version="1.0" encoding="utf-8"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
  <Default Extension=".json" ContentType="application/json"/>
  <Default Extension=".js" ContentType="application/javascript"/>
  <Default Extension=".md" ContentType="text/markdown"/>
  <Default Extension=".vsixmanifest" ContentType="text/xml"/>
</Types>
"""

VSIX_MANIFEST = """<?xml version="1.0" encoding="utf-8"?>
<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011" xmlns:d="http://schemas.microsoft.com/developer/vsx-schema-design/2011">
  <Metadata>
    <Identity Language="en-US" Id="pawift" Version="0.1.0" Publisher="pawift-lang"/>
    <DisplayName>Pawift Language Support</DisplayName>
    <Description xml:space="preserve">Syntax highlighting, snippets, and Run/Build/Check commands for the Pawift (.sw) programming language.</Description>
    <Tags>pawift,swift,pascal,dsp,realtime</Tags>
    <Categories>Programming Languages,Snippets</Categories>
    <GalleryFlags>Public</GalleryFlags>
    <Properties>
      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="^1.75.0"/>
      <Property Id="Microsoft.VisualStudio.Code.ExtensionDependencies" Value=""/>
      <Property Id="Microsoft.VisualStudio.Code.ExtensionPack" Value=""/>
      <Property Id="Microsoft.VisualStudio.Code.ExtensionKind" Value="workspace"/>
    </Properties>
  </Metadata>
  <Installation>
    <InstallationTarget Id="Microsoft.VisualStudio.Code"/>
  </Installation>
  <Dependencies/>
  <Assets>
    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true"/>
  </Assets>
</PackageManifest>
"""

FILES = [
    "package.json",
    "language-configuration.json",
    "extension.js",
    "syntaxes/pawift.tmLanguage.json",
    "snippets/pawift.json",
]

with zipfile.ZipFile(OUT_VSIX, "w", compression=zipfile.ZIP_DEFLATED) as zf:
    zf.writestr("[Content_Types].xml", CONTENT_TYPES_XML)
    zf.writestr("extension.vsixmanifest", VSIX_MANIFEST)
    for rel in FILES:
        full = os.path.join(ROOT, rel)
        zf.write(full, f"extension/{rel}")

print(f"Built {OUT_VSIX}")
