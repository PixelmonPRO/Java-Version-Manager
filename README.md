<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/header-dark.svg">
    <img src="docs/images/header-light.svg" alt="Java Version Manager" width="100%">
  </picture>
</h1>

<p align="center"><strong>Choose a JDK for one command, one project, or your Windows account.</strong></p>

<p align="center">
  <a href="CHANGELOG.md"><img alt="Windows x64 · 2.0.0" src="https://img.shields.io/badge/Windows_x64-2.0.0-13836f"></a>
  <a href="https://github.com/PixelmonPRO/Java-Version-Manager/actions/workflows/ci.yml"><img alt="Windows CI" src="https://github.com/PixelmonPRO/Java-Version-Manager/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <a href="https://github.com/PixelmonPRO/Java-Version-Manager/releases"><img alt="Downloads across all releases" src="https://img.shields.io/github/downloads/PixelmonPRO/Java-Version-Manager/total?color=13836f&amp;label=all%20downloads"></a>
  <a href="ADDITIONAL-TERMS.txt"><img alt="AGPL-3.0-only + §7" src="https://img.shields.io/badge/license-AGPL--3.0%20%2B%20%C2%A77-375d82"></a>
</p>

<p align="center">
  <strong>English</strong> · <a href="README.ru.md">Русский</a> · <a href="docs/README.md#users">Documentation</a> · <a href="docs/releases/2.0.0.md">Release&nbsp;notes</a><br>
  <a href="docs/guides/development.md#build-and-test"><strong>Build&nbsp;2.0.0</strong></a> · <a href="https://github.com/PixelmonPRO/Java-Version-Manager/releases">All&nbsp;releases</a> · <a href="https://github.com/PixelmonPRO/Java-Version-Manager/tree/archive/1.x">Archive&nbsp;1.x</a>
</p>

<p align="center">Windows x64 · Installer or portable edition · Java is installed separately</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/manager.png">
  <img src="docs/images/manager-light.png" width="100%" alt="GraalVM 21 selected beside the installed JDKs. PATH and JAVA_HOME still point to Zulu 8.">
</picture>

## Try Java 21 without changing your default

1. In [Releases](https://github.com/PixelmonPRO/Java-Version-Manager/releases), look for **v2.0.0** and download the installer `Java-Version-Manager-2.0.0-setup-x64.exe` or the portable `Java-Version-Manager-2.0.0-windows-x64.zip` with its `.sha256` file. If v2.0.0 isn’t listed, [build it locally](docs/guides/development.md#build-and-test). For the archived PowerShell version, see the [1.x download guide](docs/legacy/README.md).
2. [Check SHA-256](docs/guides/getting-started.md). Run Setup to choose your shortcuts, or extract the whole ZIP and open **java-manager.exe**. The executables are unsigned.
3. Press **Ctrl+F**, type `21`, then select a JDK. No match? Open **Catalog** with **Ctrl+4** to install one.
4. Click **Open terminal** and run `java -version`. Only that terminal and its child processes use the new selection. Close it to finish.

<details>
<summary><strong>Watch the 12-second demo</strong> · Find a JDK and review the changes before applying them</summary>

![Filtering the installed list, choosing GraalVM 21, opening the default Java preview and cancelling](docs/images/switch.gif)

The preview shows which Java wins on PATH. This example cancels the change with Esc.

</details>

## How far should the change reach?

| Scope | From the app | What changes |
| --- | --- | --- |
| One terminal | **Ctrl+Enter** in Installed | A new shell gets the selected Java. Existing shells keep theirs. |
| One project | **Ctrl+3** | Save a local path in `.java-version`. [IDE settings](docs/IDE.md) are separate. |
| User PATH | **Ctrl+P** | Preview the selected `bin` folder at the start of the user PATH. |
| Windows account | **Ctrl+E** | Choose which of `JAVA_HOME`, `JDK_HOME` and PATH to update. **Ctrl+7** opens recovery. |

**Still seeing the old version?** A system PATH entry can win over the user PATH. Open **Diagnostics** with **Ctrl+2** to see the executable Windows finds first. [Troubleshoot the selection](docs/guides/troubleshooting.md#wrong-version).

## Find, install and update

![Catalog vendors — Temurin, Zulu, Corretto, Liberica, GraalVM and GraalVM CE](docs/images/vendors.svg)

| [Catalog](docs/images/catalog.png) | [Updates](docs/images/updates.png) | [Environment preview](docs/images/environment.png) |
| :---: | :---: | :---: |
| [![JDK, JRE and JavaFX options](docs/images/catalog.png)](docs/images/catalog.png) | [![Installed builds with compatible updates](docs/images/updates.png)](docs/images/updates.png) | [![Current and proposed values with a PATH warning](docs/images/environment.png)](docs/images/environment.png) |

Select a screenshot to see it at full size.

- **Catalog** filters by Java version, JDK or JRE, and JavaFX support. Availability depends on the vendor. Check the archive URL, checksum and destination before installing.
- **Updates** checks detected installations with **Ctrl+5**, then **F5**. An external JDK gets a separate installation. Managed packages can be updated in place and rolled back when a backup exists.
- **Manager updates** work for installed and portable copies. Choose **Download update** on the same tab. After SHA-256 and GitHub provenance checks, select **Update and restart**. Startup checks are optional.
- **Trash** holds managed copies. **Ctrl+8** opens it. **Enter** previews recovery. **Delete** opens a separate confirmation for permanent removal.

## From PowerShell

Run these commands in the folder containing `set-java.exe`, whether you used Setup or the portable ZIP. The last one starts the first listed Java in a child process. Check the list first and replace `#1` with the row you want.

```powershell
.\set-java.exe list
.\set-java.exe doctor
.\set-java.exe run '#1' -- java -version
```

[CLI and project examples](docs/guides/getting-started.md#choose-the-scope) · [Common questions](docs/guides/troubleshooting.md) · [Build from source](docs/guides/development.md#build-and-test)

<details>
<summary><strong>Shortcuts and languages</strong></summary>

| Keys | Action |
| --- | --- |
| Ctrl+1 · F5 | Return to Installed and rescan |
| F2 · Ctrl+D | Edit the selected profile or toggle a favorite |
| Shift+F10 | Open the selected Java’s menu |
| Ctrl+I · Ctrl+Delete | Preview importing an external copy or moving a managed copy to Trash |
| Ctrl+6 · Ctrl+G | Open Settings and cycle through the languages |
| Ctrl+L · Ctrl+M | Switch theme or change the motion preference in Settings |
| F1 · F3 | Open About or view a storage report |

The app follows Windows by default. Available languages are English, Русский, Deutsch, Español, Français, Português (Brasil) and 简体中文.

</details>

## Project

[Contribute](CONTRIBUTING.md) · [Security](SECURITY.md) · [Support Articuno](DONATE.md) · [Changelog](CHANGELOG.md)

Java Version Manager - Copyright (C) 2026 Articuno

[Source](https://github.com/PixelmonPRO/Java-Version-Manager) · [AGPL-3.0-only](LICENSE) with [additional terms under section 7](ADDITIONAL-TERMS.txt) · [Trademarks](TRADEMARKS.md) · [Commercial licensing](COMMERCIAL.md)

The portable package contains no JDK or JRE. Their authors and rights holders retain their rights. Each build has its own licence. [Java distributions](JAVA-DISTRIBUTIONS.txt) · [Notices](NOTICE) · [PowerShell 1.x licence](LICENSES/CC-BY-NC-4.0.txt)
