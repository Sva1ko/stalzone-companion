use std::path::Path;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceIntent {
    SplitLoot { amount: u64, players: u64 },
    Help,
    Unknown,
}

/// Converts captured mono 16 kHz audio samples to Russian text using the
/// multilingual Whisper model shipped with the application.
pub fn transcribe_russian(samples: &[f32], model_path: &Path) -> Result<String, String> {
    if samples.is_empty() {
        return Err("Не удалось записать звук с микрофона.".into());
    }
    let context = WhisperContext::new_with_params(
        model_path.to_string_lossy().as_ref(),
        WhisperContextParameters::default(),
    ).map_err(|e| format!("Не удалось загрузить модель распознавания: {e}"))?;
    let mut state = context.create_state().map_err(|e| format!("Ошибка запуска распознавания: {e}"))?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("ru"));
    params.set_n_threads(4);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    state.full(params, samples).map_err(|e| format!("Ошибка распознавания речи: {e}"))?;
    let mut transcript = String::new();
    for segment in state.as_iter() {
        transcript.push_str(&segment.to_string());
    }
    let transcript = transcript.trim().to_string();
    if transcript.is_empty() { Err("Речь не распознана. Попробуй ещё раз.".into()) } else { Ok(transcript) }
}

/// Parses recognized Russian text into safe, deterministic local actions.
pub fn parse_intent(text: &str) -> VoiceIntent {
    let normalized = text.to_lowercase().replace('ё', "е");
    if normalized.contains("помощь") || normalized.contains("что ты умеешь") {
        return VoiceIntent::Help;
    }
    let players = if normalized.contains("на двоих") || normalized.contains("на двух")
        || normalized.contains("на 2") || normalized.contains("пополам") { Some(2) }
    else if normalized.contains("на троих") || normalized.contains("на трех") || normalized.contains("на 3") { Some(3) }
    else if normalized.contains("на четверых") || normalized.contains("на 4") { Some(4) }
    else { None };
    let Some(players) = players else { return VoiceIntent::Unknown; };
    for token in normalized.split_whitespace() {
        let digits: String = token.chars().filter(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            if let Ok(amount) = digits.parse::<u64>() {
                return VoiceIntent::SplitLoot { amount, players };
            }
        }
    }
    VoiceIntent::Unknown
}

pub fn split_evenly(total: u64, players: u64) -> Option<(u64, u64)> {
    if players == 0 { None } else { Some((total / players, total % players)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn parses_split_two() {
        assert_eq!(parse_intent("СТАЛ раздели 800000 на двоих"), VoiceIntent::SplitLoot { amount: 800000, players: 2 });
    }
    #[test] fn parses_split_three() {
        assert_eq!(parse_intent("раздели 1500000 на троих"), VoiceIntent::SplitLoot { amount: 1500000, players: 3 });
    }
    #[test] fn does_not_guess_ambiguous_request() {
        assert_eq!(parse_intent("раздели добычу"), VoiceIntent::Unknown);
    }
}
