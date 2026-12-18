#!/usr/bin/env python3
"""Generate a WiX source file for the Windows installer.

Reads the crate version from Cargo.toml, walks the `examples/` tree, and emits
a `.wxs` that installs `crayon.exe` + `examples/` into `Program Files\\Crayon`,
plus a Start-menu shortcut. Component GUIDs are deterministic (md5 of their id)
so upgrades keep stable component identities.

Usage: gen_wxs.py <path-to-crayon.exe> > crayon.wxs
"""

import hashlib
import os
import re
import sys
import uuid

DEFAULT_VERSION = "1.2.0"
UPGRADE_CODE = "B9F1E5A2-3C7D-4E6F-9A8B-1C2D3E4F5A6B"
ICON = os.path.abspath("assets/crayon.ico")


def read_version() -> str:
    try:
        with open("Cargo.toml", encoding="utf-8") as handle:
            for line in handle:
                match = re.match(r'^version\s*=\s*"([^"]+)"', line)
                if match:
                    return match.group(1)
    except OSError:
        pass
    return DEFAULT_VERSION


def xml_escape(text: str) -> str:
    return (
        text.replace("&", "&amp;")
        .replace('"', "&quot;")
        .replace("<", "&lt;")
        .replace(">", "&gt;")
    )


def guid_for(seed: str) -> str:
    digest = hashlib.md5(seed.encode("utf-8")).digest()
    return "{" + str(uuid.UUID(bytes=digest)).upper() + "}"


def id_for(name: str) -> str:
    ident = re.sub(r"[^A-Za-z0-9_.]", "_", name)
    if not ident or ident[0].isdigit():
        ident = "_" + ident
    return ident


def emit_examples() -> tuple[str, list[str]]:
    """Return (directory_xml, component_ids) for the `examples/` subtree."""
    lines: list[str] = []
    component_ids: list[str] = []

    def walk(path: str, dir_id: str, name: str) -> None:
        lines.append(f'<Directory Id="{dir_id}" Name="{xml_escape(name)}">')
        entries = sorted(os.listdir(path))
        files = [
            entry
            for entry in entries
            if os.path.isfile(os.path.join(path, entry)) and not entry.startswith(".")
        ]
        subdirs = [
            entry
            for entry in entries
            if os.path.isdir(os.path.join(path, entry)) and not entry.startswith(".")
        ]

        if files:
            component_id = dir_id + "_files"
            component_ids.append(component_id)
            lines.append(
                f'<Component Id="{component_id}" Guid="{guid_for(component_id)}">'
            )
            for index, filename in enumerate(files):
                source = os.path.abspath(os.path.join(path, filename))
                file_id = f"{dir_id}_f{index}_{id_for(filename)}"
                key_path = ' KeyPath="yes"' if index == 0 else ""
                lines.append(
                    f'<File Id="{file_id}" Source="{xml_escape(source)}"{key_path} />'
                )
            lines.append("</Component>")

        for subdir in subdirs:
            walk(os.path.join(path, subdir), f"{dir_id}_{id_for(subdir)}", subdir)

        lines.append("</Directory>")

    walk("examples", "ExamplesDir", "examples")
    return "\n".join(lines), component_ids


def main() -> None:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        sys.exit(1)

    exe = os.path.abspath(sys.argv[1])
    version = read_version()
    example_xml, example_components = emit_examples()
    association_xml = f"""<Component Id="IconFile" Guid="{guid_for('IconFile')}">
            <File Id="CrayonIconFile" Source="{xml_escape(ICON)}" Name="crayon.ico" KeyPath="yes" />
          </Component>
          <Component Id="CrayonScriptAssociation" Guid="{guid_for('CrayonScriptAssociation')}">
            <RegistryValue Root="HKCR" Key=".crayon" Type="string" Value="Crayon.Script" KeyPath="yes" />
            <RegistryValue Root="HKCR" Key=".crayon" Name="Content Type" Type="string" Value="text/x-crayon" />
            <RegistryValue Root="HKCR" Key=".crayon" Name="PerceivedType" Type="string" Value="document" />
            <RegistryValue Root="HKCR" Key="Crayon.Script" Type="string" Value="Crayon Script" />
            <RegistryValue Root="HKCR" Key="Crayon.Script\\DefaultIcon" Type="string" Value="[INSTALLDIR]crayon.ico,0" />
            <RegistryValue Root="HKCR" Key="Crayon.Script\\shell" Type="string" Value="open" />
            <RegistryValue Root="HKCR" Key="Crayon.Script\\shell\\open\\command" Type="string" Value="&quot;[INSTALLDIR]crayon.exe&quot; &quot;%1&quot;" />
          </Component>
          <Component Id="CramAssociation" Guid="{guid_for('CramAssociation')}">
            <RegistryValue Root="HKCR" Key=".cram" Type="string" Value="Crayon.Program" KeyPath="yes" />
            <RegistryValue Root="HKCR" Key=".cram" Name="Content Type" Type="string" Value="application/x-crayon-cram" />
            <RegistryValue Root="HKCR" Key=".cram" Name="PerceivedType" Type="string" Value="document" />
            <RegistryValue Root="HKCR" Key="Crayon.Program" Type="string" Value="Crayon Program" />
            <RegistryValue Root="HKCR" Key="Crayon.Program\\DefaultIcon" Type="string" Value="[INSTALLDIR]crayon.ico,0" />
            <RegistryValue Root="HKCR" Key="Crayon.Program\\shell" Type="string" Value="open" />
            <RegistryValue Root="HKCR" Key="Crayon.Program\\shell\\open\\command" Type="string" Value="&quot;[INSTALLDIR]crayon.exe&quot; &quot;%1&quot;" />
          </Component>
          <Component Id="CrappAssociation" Guid="{guid_for('CrappAssociation')}">
            <RegistryValue Root="HKCR" Key=".crapp" Type="string" Value="Crayon.Application" KeyPath="yes" />
            <RegistryValue Root="HKCR" Key=".crapp" Name="Content Type" Type="string" Value="application/x-crayon-crapp" />
            <RegistryValue Root="HKCR" Key=".crapp" Name="PerceivedType" Type="string" Value="document" />
            <RegistryValue Root="HKCR" Key="Crayon.Application" Type="string" Value="Crayon Application" />
            <RegistryValue Root="HKCR" Key="Crayon.Application\\DefaultIcon" Type="string" Value="[INSTALLDIR]crayon.ico,0" />
            <RegistryValue Root="HKCR" Key="Crayon.Application\\shell" Type="string" Value="open" />
            <RegistryValue Root="HKCR" Key="Crayon.Application\\shell\\open\\command" Type="string" Value="&quot;[INSTALLDIR]crayon.exe&quot; &quot;%1&quot;" />
          </Component>"""
    association_components = [
        "IconFile",
        "CrayonScriptAssociation",
        "CramAssociation",
        "CrappAssociation",
    ]
    feature_refs = "\n".join(
        f'<ComponentRef Id="{component}" />'
        for component in example_components + association_components
    )

    print(
        f"""<?xml version="1.0" encoding="utf-8"?>
<Wix xmlns="http://schemas.microsoft.com/wix/2006/wi">
  <Product Id="*"
           Name="Crayon"
           Language="1033"
           Version="{version}"
           Manufacturer="Sylvain Saucier"
           UpgradeCode="{{{UPGRADE_CODE}}}">
    <Package InstallerVersion="200"
             Compressed="yes"
             InstallScope="perMachine"
             Description="Crayon — crayon drawing and programming studio" />
    <Media Id="1" Cabinet="crayon.cab" EmbedCab="yes" />
    <MajorUpgrade DowngradeErrorMessage="A newer version of Crayon is already installed." />

    <Directory Id="TARGETDIR" Name="SourceDir">
      <Directory Id="ProgramFiles64Folder">
        <Directory Id="INSTALLDIR" Name="Crayon">
          <Component Id="MainExe" Guid="{guid_for('MainExe')}">
            <File Id="CrayonExe" Source="{xml_escape(exe)}" KeyPath="yes" />
          </Component>
          {association_xml}
          {example_xml}
        </Directory>
      </Directory>
      <Directory Id="ProgramMenuFolder">
        <Directory Id="CrayonStartMenuFolder" Name="Crayon">
          <Component Id="ApplicationShortcut" Guid="{guid_for('ApplicationShortcut')}">
            <Shortcut Id="StartMenuShortcut"
                      Name="Crayon"
                      Description="Crayon — crayon drawing and programming studio"
                      Icon="crayon.ico"
                      Target="[INSTALLDIR]crayon.exe"
                      WorkingDirectory="INSTALLDIR" />
            <RemoveFolder Id="RemoveCrayonStartMenuFolder" On="uninstall" />
            <RegistryValue Root="HKCU"
                           Key="Software\\Crayon"
                           Name="installed"
                           Type="integer"
                           Value="1"
                           KeyPath="yes" />
          </Component>
        </Directory>
      </Directory>
    </Directory>

    <Feature Id="MainFeature" Title="Crayon" Level="1">
      <ComponentRef Id="MainExe" />
      <ComponentRef Id="ApplicationShortcut" />
      {feature_refs}
    </Feature>

    <Icon Id="crayon.ico" SourceFile="{xml_escape(ICON)}" />
    <Property Id="ARPPRODUCTICON" Value="crayon.ico" />
  </Product>
</Wix>
"""
    )


if __name__ == "__main__":
    main()
