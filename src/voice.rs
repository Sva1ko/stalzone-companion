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
        .map_err(|e| format!("Не удалось получить число сегментов: {e}"))?;
    for index in 0..segment_count {
        let text = state.full_get_segment_text(index)
            .map_err(|e| format!("Не удалось прочитать сегмент речи: {e}"))?;
        transcript.push_str(&text);
    }
    let transcript = transcript.trim().to_string();
    if transcript.is_empty() { Err("Речь не распознана. Попробуй ещё раз.".into()) } else { Ok(transcript) }
}

/// Normalize ordinary Russian spelling while preserving decimals in numeric tokens.
fn tokens(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.to_lowercase().replace('ё', "е").chars().collect();
    let mut cleaned = String::new();
    for (i, &ch) in chars.iter().enumerate() {
        let decimal = (ch == ',' || ch == '.') && i > 0 && i + 1 < chars.len()
            && chars[i - 1].is_ascii_digit() && chars[i + 1].is_ascii_digit();
        cleaned.push(if ch.is_alphanumeric() || decimal { ch } else { ' ' });
    }
    cleaned.split_whitespace().map(str::to_owned).collect()
}
fn word_number(w: &str) -> Option<u64> {
    Some(match w {
        "ноль" => 0, "один"|"одна"|"одно"|"одного"|"одному" => 1,
        "два"|"две"|"двое"|"двоих"|"двух"|"двоим" => 2,
        "три"|"трое"|"троих"|"трех"|"трем" => 3,
        "четыре"|"четверо"|"четверых"|"четырех" => 4,
        "пять"|"пятеро"|"пятерых"|"пяти" => 5,
        "шесть"|"шестеро"|"шестерых"|"шести" => 6,
        "семь"|"семеро"|"семерых"|"семи" => 7,
        "восемь"|"восьмеро"|"восьмерых"|"восьми" => 8,
        "девять"|"девятеро"|"девятерых"|"девяти" => 9,
        "десять"|"десятерых"|"десяти" => 10,
        "одиннадцать" => 11, "двенадцать" => 12, "тринадцать" => 13,
        "четырнадцать" => 14, "пятнадцать" => 15, "шестнадцать" => 16,
        "семнадцать" => 17, "восемнадцать" => 18, "девятнадцать" => 19,
        "двадцать" => 20, "тридцать" => 30, "сорок" => 40, "пятьдесят" => 50,
        "шестьдесят" => 60, "семьдесят" => 70, "восемьдесят" => 80,
        "девяносто" => 90, "сто" => 100, "двести" => 200, "триста" => 300,
        "четыреста" => 400, "пятьсот" => 500, "шестьсот" => 600,
        "семьсот" => 700, "восемьсот" => 800, "девятьсот" => 900,
        _ => return None,
    })
}
fn scale(w: &str) -> Option<u64> {
    match w {
        "тысяча"|"тысячи"|"тысяч"|"тысячу"|"тыс"|"к" => Some(1_000),
        "миллион"|"миллиона"|"миллионов"|"млн" => Some(1_000_000),
        "миллиард"|"миллиарда"|"миллиардов"|"млрд" => Some(1_000_000_000),
        _ => None,
    }
}
fn number_group(group: &[String], multiplier: u64) -> Option<u64> {
    if group.is_empty() { return if multiplier > 1 { Some(multiplier) } else { None }; }
    if group.len() == 1 {
        let token = &group[0];
        if let Ok(n) = token.parse::<u64>() { return n.checked_mul(multiplier); }
        if let Some((a,b)) = token.split_once([',', '.']) {
            let den = 10u64.checked_pow(b.len().try_into().ok()?)?;
            let numerator = a.parse::<u64>().ok()?.checked_mul(den)?.checked_add(b.parse::<u64>().ok()?)?;
            let scaled = numerator.checked_mul(multiplier)?;
            return if scaled % den == 0 { Some(scaled / den) } else { None };
        }
    }
    if group.iter().all(|w| w.chars().all(|c| c.is_ascii_digit())) {
        if group.iter().skip(1).all(|w| w.len() == 3) {
            return group.concat().parse::<u64>().ok()?.checked_mul(multiplier);
        }
        return None;
    }
    let mut sum = 0u64;
    let mut previous = 1000;
    for w in group {
        let value = word_number(w)?;
        let order = if value >= 100 { 100 } else if value >= 20 { 10 } else { 1 };
        if order >= previous || (previous == 10 && value >= 10) { return None; }
        previous = order;
        sum = sum.checked_add(value)?;
    }
    sum.checked_mul(multiplier)
}
fn parse_amount(words: &[String]) -> Option<u64> {
    let filtered: Vec<String> = words.iter().filter(|w| !matches!(w.as_str(), "рублей"|"рубля"|"рубль"|"руб"|"денег"|"пожалуйста"|"лут"|"добычу"|"выручку")).cloned().collect();
    let mut start = 0;
    let mut total = 0u64;
    let mut last_scale = u64::MAX;
    for (i, w) in filtered.iter().enumerate() {
        if let Some(multiplier) = scale(w) {
            if multiplier >= last_scale { return None; }
            total = total.checked_add(number_group(&filtered[start..i], multiplier)?)?;
            last_scale = multiplier;
            start = i + 1;
        }
    }
    if start < filtered.len() {
        total = total.checked_add(number_group(&filtered[start..], 1)?)?;
    } else if start == 0 { return None; }
    Some(total)
}
pub fn parse_intent(text: &str) -> VoiceIntent {
    let words = tokens(text);
    if words.iter().any(|w| w == "помощь") || words.windows(3).any(|w| w[0] == "что" && w[1] == "ты" && w[2] == "умеешь") {
        return VoiceIntent::Help;
    }
    let Some(action) = words.iter().position(|w| matches!(w.as_str(), "раздели"|"подели"|"разделить"|"поделить"|"распредели"|"разбей")) else { return VoiceIntent::Unknown; };
    let tail = &words[action+1..];
    let (amount, players) = if let Some(i) = tail.iter().rposition(|w| matches!(w.as_str(), "на"|"между")) {
        let count = tail[i+1..].iter().filter(|w| !matches!(w.as_str(), "человек"|"человека"|"игроков"|"игрока"|"игроками"|"людей"|"пожалуйста")).cloned().collect::<Vec<_>>();
        (parse_amount(&tail[..i]), number_group(&count, 1))
    } else if let Some(i) = tail.iter().position(|w| w == "пополам") {
        (parse_amount(&tail[..i]), Some(2))
    } else { return VoiceIntent::Unknown; };
    match (amount,players) {
        (Some(amount),Some(players)) if (1..=20).contains(&players) => VoiceIntent::SplitLoot { amount, players },
        _ => VoiceIntent::Unknown,
    }
}

pub fn spoken_reply(intent: &VoiceIntent) -> String {
    match intent {
        VoiceIntent::SplitLoot { amount, players } => {
            let (each, rest) = split_evenly(*amount,*players).unwrap_or((0,0));
            if rest == 0 { format!("Каждому по {each} рублей.") } else { format!("Каждому по {each} рублей. Остаток {rest}.") }
        }
        VoiceIntent::Help => "Умею делить выручку. Скажи: раздели три миллиона на троих.".into(),
        VoiceIntent::Unknown => "Не понял команду. Скажи, какую сумму и на сколько игроков разделить.".into(),
    }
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
    #[test] fn understands_russian_amounts() {
        assert_eq!(parse_intent("Василий, подели три миллиона на троих"), VoiceIntent::SplitLoot { amount: 3_000_000, players: 3 });
        assert_eq!(parse_intent("раздели 3 миллиона на 3"), VoiceIntent::SplitLoot { amount: 3_000_000, players: 3 });
        assert_eq!(parse_intent("подели 3 000 000 на троих"), VoiceIntent::SplitLoot { amount: 3_000_000, players: 3 });
        assert_eq!(parse_intent("подели 3,5 миллиона на четверых"), VoiceIntent::SplitLoot { amount: 3_500_000, players: 4 });
        assert_eq!(parse_intent("раздели два миллиона пятьсот тысяч на десять игроков"), VoiceIntent::SplitLoot { amount: 2_500_000, players: 10 });
        assert_eq!(parse_intent("подели три миллиона на ноль"), VoiceIntent::Unknown);
        assert_eq!(parse_intent("на 3"), VoiceIntent::Unknown);
    }
    #[test] fn does_not_guess_ambiguous_request() {
        assert_eq!(parse_intent("раздели добычу"), VoiceIntent::Unknown);
    }
}
