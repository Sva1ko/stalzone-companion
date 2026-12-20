use std::{path::Path, sync::{Arc, Mutex}, time::Duration};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceIntent {
    SplitLoot { amount: u64, players: u64 },
    Help,
    Unknown,
}

/// Records a short push-to-talk sample from the default Windows microphone,
/// converts it to mono 16 kHz, then transcribes it with the bundled model.
pub fn record_and_transcribe(model_path: &Path, seconds: u64) -> Result<String, String> {
    let host = cpal::default_host();
    let device = host.default_input_device().ok_or("Микрофон не найден. Подключи микрофон и проверь разрешения Windows.")?;
    let supported = device.default_input_config().map_err(|e| format!("Не удалось открыть настройки микрофона: {e}"))?;
    let sample_rate = supported.sample_rate().0 as usize;
    let channels = supported.channels() as usize;
    let config: cpal::StreamConfig = supported.clone().into();
    let samples = Arc::new(Mutex::new(Vec::<f32>::new()));
    let buffer = samples.clone();
    let err_fn = |err| eprintln!("Microphone stream error: {err}");
    let stream = match supported.sample_format() {
        cpal::SampleFormat::F32 => device.build_input_stream(&config, move |data: &[f32], _| {
            if let Ok(mut out) = buffer.lock() { out.extend_from_slice(data); }
        }, err_fn, None),
        cpal::SampleFormat::I16 => device.build_input_stream(&config, move |data: &[i16], _| {
            if let Ok(mut out) = buffer.lock() { out.extend(data.iter().map(|v| *v as f32 / i16::MAX as f32)); }
        }, err_fn, None),
        cpal::SampleFormat::U16 => device.build_input_stream(&config, move |data: &[u16], _| {
            if let Ok(mut out) = buffer.lock() { out.extend(data.iter().map(|v| (*v as f32 / u16::MAX as f32) * 2.0 - 1.0)); }
        }, err_fn, None),
        format => return Err(format!("Формат микрофона {format:?} пока не поддерживается.")),
    }.map_err(|e| format!("Не удалось запустить микрофон: {e}"))?;
    stream.play().map_err(|e| format!("Windows не разрешила доступ к микрофону: {e}"))?;
    std::thread::sleep(Duration::from_secs(seconds.clamp(2, 10)));
    drop(stream);
    let captured = samples.lock().map_err(|_| "Ошибка буфера микрофона")?.clone();
    if captured.is_empty() { return Err("Микрофон не передал аудиоданные.".into()); }

    let mono: Vec<f32> = captured.chunks(channels).map(|frame| {
        frame.iter().copied().sum::<f32>() / frame.len().max(1) as f32
    }).collect();
    let target_len = mono.len().saturating_mul(16_000) / sample_rate.max(1);
    let resampled: Vec<f32> = (0..target_len).map(|i| {
        let source = i as f32 * sample_rate as f32 / 16_000.0;
        let left = source.floor() as usize;
        let right = (left + 1).min(mono.len() - 1);
        let fraction = source - left as f32;
        mono[left.min(mono.len()-1)] * (1.0 - fraction) + mono[right] * fraction
    }).collect();
    transcribe_russian(&resampled, model_path)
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
    let segment_count = state.full_n_segments()
        .map_err(|e| format!("Не удалось получить сегменты распознавания: {e}"))?;
    for index in 0..segment_count {
        let segment = state.get_segment(index)
            .map_err(|e| format!("Не удалось прочитать сегмент речи: {e}"))?;
        let text = segment.to_str()
            .map_err(|e| format!("Не удалось декодировать текст речи: {e}"))?;
        transcript.push_str(text);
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
