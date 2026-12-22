<p align="center">
  <img src="ui/banner.png" alt="GreenPrism Launcher" width="100%" />
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-10%20%2F%2011-0078D6?logo=windows&logoColor=white" alt="Windows 10/11" />
  <img src="https://img.shields.io/badge/Rust-Tauri%20v2-orange?logo=rust&logoColor=white" alt="Rust + Tauri v2" />
  <img src="https://img.shields.io/badge/Version-1.2.0-1bd96a" alt="v1.2.0" />
  <img src="https://img.shields.io/badge/License-MIT-1bd96a" alt="MIT License" />
</p>

<p align="center">
  🇷🇺 <a href="README.md">Русский</a> · 🇬🇧 <b>English</b>
</p>

Fast, lightweight Minecraft launcher for Windows built with Rust and Tauri. One ~6.5 MB `.exe` — starts up fast and stays out of your way.

## Features

- **All mod loaders:** Vanilla, Fabric, Quilt, Forge, and NeoForge. Downloads the right Java automatically, and lets you switch loaders or versions anytime without touching your worlds, configs, or resource packs.
- **Mods and modpacks:** search and install directly from Modrinth and CurseForge (mods, resource packs, shaders, data packs, and modpacks). Pulls required dependencies automatically and updates mods in one click.
- **Import & export:** drag and drop a `.mrpack`, a CurseForge archive, or a plain `.zip` with mods right into the window. Exporting your own pack to `.mrpack` is just as easy.
- **Crash help:** when the game crashes, the launcher reads the log and tells you what went wrong (low RAM, wrong Java, missing dependency, or a broken mod), lets you disable the culprit mod, or upload the log to `mclo.gs`.
- **Accounts & skins:** official Microsoft OAuth 2.0 login for licensed Minecraft: Java Edition, offline profiles (available after signing in with Microsoft), and a built-in 3D skin preview.
- **Nice extras:** instance cloning, `.zip` world backups, screenshot gallery with clipboard copy, live server status ping, and per-instance RAM / Java / window resolution settings.
- **Customization:** multiple themes, custom backgrounds (including GIFs) with blur and dim sliders, and Discord Rich Presence.

## Download

Grab `GreenPrism.exe` from [Releases](https://github.com/d0nhay/GreenPrism/releases) — no installer needed, just run it.

## Building from source

You'll need [Rust](https://rustup.rs/) and [Visual Studio C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) (*Desktop development with C++* workload).

```bash
git clone https://github.com/d0nhay/GreenPrism.git
cd GreenPrism
```

Run **`2_BUILD_RELEASE.bat`** — it builds the project and drops **`GreenPrism.exe`** into the root folder.

## CurseForge

Release builds have CurseForge search working out of the box. If you build from source, Modrinth works with no key at all, and for CurseForge you can paste your own API key in Settings (or put it in `src-tauri/local_secrets.txt` using `src-tauri/local_secrets.example.txt` as a template).

## Data folder

All instances, settings, and game files are stored in `%USERPROFILE%\.greenprism_launcher`.

## License & Privacy

[MIT](LICENSE) · [Privacy Policy](PRIVACY.md)

---

**NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.**
