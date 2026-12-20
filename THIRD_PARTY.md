# Third-party data and voice resources

- EXBO Studio's public STALZONE item database (RU), from https://github.com/EXBO-Studio/stalzone-database. The application uses official item metadata and links to the source; the catalogue license is shipped in this directory. Live auction data is not included.
- OpenAI Whisper multilingual base model (MIT), converted by whisper.cpp: https://huggingface.co/ggerganov/whisper.cpp. License included.
- Piper command-line speech synthesizer, pinned legacy 2023.11.14-2 release: https://github.com/rhasspy/piper/releases/tag/2023.11.14-2. Corresponding engine source and upstream license notices: https://github.com/rhasspy/piper/tree/2023.11.14-2. See the licenses bundled with the executable, including its eSpeak NG dependency.
- Voice files are the Dmitri and Irina medium models from the rhasspy/piper-voices repository, revision a31bce3ed50c05399b2a830efd1c607df03cf4b5. See the downloaded per-voice model cards. Dmitri's data is CC0; Irina's card identifies an unknown dataset license. This installer is a development/test build, not cleared for public redistribution with Irina until those rights are verified.

No Python installation, Windows Russian speech pack, or cloud speech API is required to run the bundled voice assistant. Models and catalogue are downloaded only during the build.
