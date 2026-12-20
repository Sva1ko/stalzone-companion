# STALZONE Companion — 0.2.0 development build

Native Rust application for Windows x64, with a Russian interface. The offline voice resources are packaged by the Windows build workflow, not downloaded after installation.

## What's in this development build

- Original colored, rounded navigation with hover animations, fixed Settings entry at bottom.
- Local wallpaper: PNG, JPEG or GIF; a built-in animated color field; option to disable animation. Custom wallpapers copied to AppData. Wallpaper textures are released when the UI is hidden or minimized.
- A configurable Russian assistant name, male/female voice selection, sound volume and microphone sensitivity. Press the command button / global hotkey or explicitly start name listening.
- Offline Whisper recognition and bundled Piper speech output. The assistant understands spoken Russian loot-split amounts, including millions and thousands, and counts from 1 to 20. No network calls are made for speech.
- Tray menu opens the app, toggles microphone listening, or exits. Default global shortcut Alt+V can be changed in Settings. Microphone starts disabled; name listening is opt-in. Settings persist locally.
- RU item catalogue sourced from EXBO's public database, with search, category/rank filters, item details, official PNG icons downloaded on demand and cached, and a two-item comparison view.
- Auction tab searches the real catalogue and opens public STALCASH monitoring. Does not fabricate or scrape prices.

## Windows installer

Open Actions → Windows build → latest successful run → Artifacts → STALZONE-Companion-Setup. The downloaded artifact contains STALZONE-Companion-Setup.exe. It installs the app, both voice models, speech engine and base recognition model. No separate program installation is required. The installer is an unsigned development build; verify it is from your repository.

## Limitations / testing

- This version does not include verified interactive map data, production auction prices, price alerts, or an artifact-build optimizer.
- For best results, speak clearly in a quiet environment; wake-name matching is based on offline transcription, not a dedicated trained wake-word engine. Recognition can be imperfect.
- The built-in voice recognizes local calculator commands (not a general-purpose AI chatbot). Name mode and microphone/voice quality need real Windows testing.
- Initial listing is bundled; item details and images are downloaded and cached when selected. The public catalogue contains most, not necessarily every, in-game item. This is an independent companion; not an EXBO product.
- Static backgrounds supported: PNG/JPEG. Animated backgrounds: GIF only, max 32 MB, first 60 frames. No MP4 video wallpaper in this version.
- Irina's training dataset license is not specified in the upstream model card. Before distributing publicly, verify the redistribution rights or replace that voice. See THIRD_PARTY.md.

Data/configuration: %APPDATA%/STALZONE Companion.
Build: Rust stable, cargo test --all-targets / cargo build --release; Windows Actions packages external open-source models and components.
