# STALZONE Companion — 0.2.2 development build

Native Rust application for Windows x64, with a Russian interface. The offline voice resources are packaged by the Windows build workflow, not downloaded after installation.

## What's in this development build

- Modern dark visual theme without gray button outlines; full-card navigation, clear typography, fixed Settings entry. The default background is static and contains no animated circles. Custom PNG/JPEG/GIF backgrounds still work.
- Local wallpaper: PNG, JPEG or GIF; GIF animation can be disabled. Custom wallpapers copied to AppData. Wallpaper textures are released when the UI is hidden or minimized.
- A configurable Russian assistant name, male/female voice selection, sound volume and microphone sensitivity. Press the command button / global hotkey or explicitly start name listening.
- Offline Whisper recognition and bundled Piper speech output. The assistant understands spoken Russian loot-split amounts, including millions and thousands, and counts from 1 to 20. No network calls are made for speech.
- Tray menu opens the app, toggles microphone listening, or exits. Default global shortcut Alt+V can be changed in Settings. Microphone starts disabled; name listening is opt-in. Settings persist locally.
- Offline RU item catalogue with official EXBO item details and PNGs bundled from a pinned snapshot; search, category/rank filters, source JSON, two-item comparison, optional online refresh.
- Local map editor: import your own PNG/JPG, pan/zoom, add and filter named markers by location, persistent storage in LocalAppData/STALZONE Companion/maps, plus links to public STALZONE WIKI and SC Tools maps. Accurate third-party map imagery is not bundled.
- Auction tab searches the real catalogue and opens public STALCASH monitoring. Does not fabricate or scrape prices.

## Windows installer

Open Actions → Windows build → latest successful run → Artifacts → STALZONE-Companion-Setup. The downloaded artifact contains STALZONE-Companion-Setup.exe. It installs the app, both voice models, speech engine, base recognition model and offline RU item catalogue. No separate program installation is required. The installer is an unsigned development build; verify it is from your repository.

## Lightweight updates

Already installed version 0.2.0 or 0.2.1? Download STALZONE-Companion-Update and run its EXE. It updates the same installation, including the offline data catalogue, without downloading or replacing the existing Whisper/Piper resources. Existing AppData settings, wallpaper and markers are not removed. Close the app in the system tray before updating.

The native Whisper/CPAL worker runs in a separate process; on native abort the GUI reports the exit code instead of closing. A conservative x64 CPU build avoids runner-specific AVX instructions. This can be slower than CPU-specific builds. Crash details are saved to %APPDATA%/STALZONE Companion/voice-error.log; no recorded words or audio are logged.

## Limitations / testing

- This version does not bundle verified real game map imagery/POI coordinates, production auction prices, price alerts, or an artifact-build optimizer.
- For best results, speak clearly in a quiet environment; wake-name matching is based on offline transcription, not a dedicated trained wake-word engine. Recognition can be imperfect.
- The built-in voice recognizes local calculator commands (not a general-purpose AI chatbot). Name mode and microphone/voice quality need real Windows testing.
- Initial listing, base item JSON and PNG icons are bundled offline from EXBO snapshot f8a4073d45d930cb605228c39acb684b314974dd. Upgraded item variants are not bundled. Optional online refresh requires internet; switch back using the Local Catalogue button. The public catalogue contains most, not necessarily every, in-game item. This is an independent companion; not an EXBO product.
- Static backgrounds supported: PNG/JPEG. Animated backgrounds: GIF only, max 32 MB, first 60 frames. No MP4 video wallpaper in this version.
- Irina's training dataset license is not specified in the upstream model card. Before distributing publicly, verify the redistribution rights or replace that voice. See THIRD_PARTY.md.

Data/configuration: %APPDATA%/STALZONE Companion.
Build: Rust stable, cargo test --all-targets / cargo build --release; Windows Actions packages external open-source models and components.

Map links: https://stalzone.wiki/maps and https://sctools.tech/maps.
