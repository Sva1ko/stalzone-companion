# STALZONE Companion

A fresh native Windows desktop companion for STALZONE, written in Rust.

## Current prototype

- Native desktop shell built with Rust + egui/eframe.
- Dark anomaly-inspired interface with red accents.
- Loot splitter with integer-safe remainder handling.
- Navigation placeholders for hybrid assistant, auction monitoring, maps, and beginner guide.

## Build locally

Install the Rust toolchain, then run:

```powershell
cargo run --release
```

## Windows executable

GitHub Actions builds a Windows x64 release executable on pushes to `main`. The workflow bundles the executable and the Russian Whisper model into one portable ZIP artifact named `stalzone-companion-windows`. The user extracts the ZIP and launches the EXE; no separate model or language-pack download is required.

## Important implementation notes

Voice recognition/synthesis, live auction data, and accurate in-game maps are not falsely simulated in this prototype. They require real data sources and dedicated implementation. The app shell and calculator work locally; the remaining sections clearly show their integration status.

## Tech

- Rust 2021
- eframe / egui
