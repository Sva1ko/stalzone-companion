use std::{path::Path, sync::{Arc, Mutex}, time::Duration};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceIntent {
    SplitLoot { amount: u64, players: u64 },
    Help,
    Unknown,
}

use std::sync::{atomic::{AtomicBool, Ordering}, mpsc::Sender};
use std::time::Instant;

#[derive(Clone, Debug)]
pub struct VoiceSettings {
    pub name: String,
    pub female: bool,
    pub volume: f32,
    pub sensitivity: f32,
}
impl Default for VoiceSettings {
    fn default() -> Self {
        Self { name: "Василий".into(), female: false, volume: 0.8, sensitivity: 0.5 }
    }
}

#[derive(Debug)]
pub enum VoiceEvent {
    Status(String),
    Heard(String),
    Reply(VoiceIntent, String),
    Error(String),
    Stopped,
}

pub struct Session {
    pub stop: Arc<AtomicBool>,
    pub force: Arc<AtomicBool>,
}
impl Drop for Session {
    fn drop(&mut self) { self.stop.store(true, Ordering::Relaxed); }
}
pub fn resource_root() -> std::path::PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| std::path::PathBuf::from("."))
}

fn record_utterance(stop: &AtomicBool, sensitivity: f32, idle: Duration) -> Result<Option<Vec<f32>>, String> {
    let host = cpal::default_host();
    let device = host.default_input_device().ok_or("Микрофон не найден. Проверь подключение и разрешения Windows.")?;
    let supported = device.default_input_config().map_err(|e| format!("Не удалось открыть микрофон: {e}"))?;
    let sample_rate = supported.sample_rate().0 as usize;
    let channels = supported.channels() as usize;
    if sample_rate == 0 || channels == 0 { return Err("Недопустимый формат записи.".into()); }
    let config: cpal::StreamConfig = supported.clone().into();
    let samples = Arc::new(Mutex::new(Vec::<f32>::new()));
    let buffer = samples.clone();
    let errors = Arc::new(Mutex::new(None::<String>));
    let err_copy = errors.clone();
    let err_fn = move |err| { if let Ok(mut e) = err_copy.lock() { *e = Some(format!("Микрофон: {err}")); } };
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
    stream.play().map_err(|e| format!("Нет доступа к микрофону: {e}"))?;
    let begin = Instant::now();
    let threshold = 0.035 - sensitivity.clamp(0.0, 1.0) * 0.032;
    let mut pre_roll = Vec::<f32>::new();
    let mut captured = Vec::<f32>::new();
    let mut started = None::<Instant>;
    let mut last_loud = Instant::now();
    loop {
        if stop.load(Ordering::Relaxed) { return Ok(None); }
        std::thread::sleep(Duration::from_millis(35));
        if let Some(err) = errors.lock().map_err(|_| "Ошибка микрофона")?.take() { return Err(err); }
        let raw = std::mem::take(&mut *samples.lock().map_err(|_| "Ошибка буфера микрофона")?);
        if raw.is_empty() {
            if begin.elapsed() > idle + Duration::from_secs(8) { return Err("Микрофон не передал данные.".into()); }
            continue;
        }
        let mono: Vec<f32> = raw.chunks(channels).map(|frame| frame.iter().copied().sum::<f32>() / frame.len() as f32).collect();
        let rms = (mono.iter().map(|x| x*x).sum::<f32>() / mono.len().max(1) as f32).sqrt();
        let now = Instant::now();
        if started.is_none() {
            pre_roll.extend_from_slice(&mono);
            let max_pre = sample_rate / 3;
            if pre_roll.len() > max_pre { pre_roll.drain(..pre_roll.len()-max_pre); }
            if rms > threshold {
                started = Some(now);
                last_loud = now;
                captured = std::mem::take(&mut pre_roll);
            } else if begin.elapsed() >= idle { return Ok(None); }
        } else {
            captured.extend_from_slice(&mono);
            if rms > threshold { last_loud = now; }
            if now.duration_since(last_loud) >= Duration::from_millis(800)
                || now.duration_since(started.unwrap()) >= Duration::from_secs(10) { break; }
        }
    }
    drop(stream);
    if captured.len() < sample_rate / 5 { return Ok(None); }
    let target_len = captured.len().saturating_mul(16_000) / sample_rate;
    let resampled = (0..target_len).map(|i| {
        let source = i as f32 * sample_rate as f32 / 16_000.0;
        let l = (source.floor() as usize).min(captured.len()-1);
        let r = (l+1).min(captured.len()-1);
        captured[l] * (1.0 - source.fract()) + captured[r] * source.fract()
    }).collect();
    Ok(Some(resampled))
}

fn transcribe(context: &WhisperContext, samples: &[f32]) -> Result<String, String> {
    let mut state = context.create_state().map_err(|e| format!("Ошибка распознавания: {e}"))?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(Some("ru"));
    params.set_n_threads(2);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    state.full(params, samples).map_err(|e| format!("Ошибка распознавания речи: {e}"))?;
    let mut transcript = String::new();
    let count = state.full_n_segments().map_err(|e| format!("Ошибка сегментов: {e}"))?;
    for index in 0..count {
        let text = state.full_get_segment_text(index).map_err(|e| format!("Ошибка текста: {e}"))?;
        transcript.push_str(&text);
    }
    Ok(transcript.trim().to_owned())
}
pub fn has_wake_name(text: &str, name: &str) -> bool {
    let phrase = tokens(name);
    let spoken = tokens(text);
    !phrase.is_empty() && spoken.windows(phrase.len()).any(|part| part == phrase.as_slice())
}

#[cfg(windows)]
pub fn speak(text: &str, settings: &VoiceSettings) -> Result<(), String> {
    use std::{io::Write, os::windows::process::CommandExt, process::{Command, Stdio}};
    let dir = resource_root().join("tts");
    let model = if settings.female {"female.onnx"} else {"male.onnx"};
    if !dir.join("piper.exe").exists() || !dir.join(model).exists() {
        return Err("В установке отсутствуют файлы голосового ответа.".into());
    }
    if settings.volume <= 0.0 { return Ok(()); }
    let mut child = Command::new(dir.join("piper.exe"))
        .current_dir(&dir).args(["--model",model,"--output-raw"])
        .creation_flags(0x08000000).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|e| format!("Не удалось запустить синтез речи: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() { writeln!(stdin,"{text}").map_err(|e| e.to_string())?; }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() || out.stdout.len() < 4 || out.stdout.len() % 2 != 0 {
        return Err("Модель голоса не смогла озвучить ответ.".into());
    }
    let len = out.stdout.len() as u32;
    let mut wave = Vec::with_capacity(len as usize + 44);
    wave.extend_from_slice(b"RIFF");
    wave.extend_from_slice(&(len+36).to_le_bytes());
    wave.extend_from_slice(b"WAVEfmt ");
    wave.extend_from_slice(&16u32.to_le_bytes());
    wave.extend_from_slice(&1u16.to_le_bytes());
    wave.extend_from_slice(&1u16.to_le_bytes());
    wave.extend_from_slice(&22050u32.to_le_bytes());
    wave.extend_from_slice(&44100u32.to_le_bytes());
    wave.extend_from_slice(&2u16.to_le_bytes());
    wave.extend_from_slice(&16u16.to_le_bytes());
    wave.extend_from_slice(b"data");
    wave.extend_from_slice(&len.to_le_bytes());
    for pcm in out.stdout.chunks_exact(2) {
        let value = i16::from_le_bytes([pcm[0],pcm[1]]);
        let sample = (value as f32 * settings.volume.clamp(0.0,1.0)).round() as i16;
        wave.extend_from_slice(&sample.to_le_bytes());
    }
    #[link(name="winmm")]
    extern "system" { fn PlaySoundW(sound: *const u16, module: *mut std::ffi::c_void, flags: u32) -> i32; }
    // SND_MEMORY | SND_NODEFAULT; synchronous playback retains the byte buffer.
    if unsafe { PlaySoundW(wave.as_ptr().cast(), std::ptr::null_mut(), 0x0004 | 0x0002) } == 0 {
        return Err("Не удалось воспроизвести ответ. Проверь устройство вывода.".into());
    }
    Ok(())
}
#[cfg(not(windows))]
pub fn speak(_: &str, _: &VoiceSettings) -> Result<(),String> {
    Err("Автономный голосовой вывод предусмотрен для Windows.".into())
}
pub fn launch(settings: VoiceSettings, hands_free: bool, tx: Sender<VoiceEvent>, repaint: eframe::egui::Context) -> Session {
    let stop = Arc::new(AtomicBool::new(false));
    let force = Arc::new(AtomicBool::new(false));
    let (worker_stop, worker_force) = (stop.clone(), force.clone());
    std::thread::spawn(move || {
        let send = |event| { let _ = tx.send(event); repaint.request_repaint(); };
        let report = |event: VoiceEvent| send(event);
        let run = || -> Result<(), String> {
            report(VoiceEvent::Status("Загружаю автономное распознавание…".into()));
            let model = resource_root().join("models/ggml-base.bin");
            let model = if model.exists() { model } else { resource_root().join("models/ggml-tiny.bin") };
            let context = WhisperContext::new_with_params(model.to_string_lossy().as_ref(), WhisperContextParameters::default())
                .map_err(|e| format!("Не удалось загрузить модель распознавания: {e}"))?;
            let mut active_until: Option<Instant> = None;
            while !worker_stop.load(Ordering::Relaxed) {
                let forced = worker_force.swap(false, Ordering::Relaxed);
                let active = forced || !hands_free || active_until.is_some_and(|t| t > Instant::now());
                report(VoiceEvent::Status(if active {"Слушаю команду…".into()} else {format!("Жду обращения «{}»", settings.name)}));
                let Some(audio) = record_utterance(&worker_stop, settings.sensitivity, Duration::from_secs(if active {12} else {30}))? else {
                    if !hands_free { break; }
                    active_until = None;
                    continue;
                };
                if worker_stop.load(Ordering::Relaxed) { break; }
                report(VoiceEvent::Status("Распознаю речь…".into()));
                let transcript = transcribe(&context, &audio)?;
                if worker_stop.load(Ordering::Relaxed) { break; }
                let requested = worker_force.swap(false, Ordering::Relaxed);
                let woke = has_wake_name(&transcript, &settings.name);
                if !active && !woke && !requested { continue; }
                report(VoiceEvent::Heard(transcript.clone()));
                let intent = parse_intent(&transcript);
                if woke && intent == VoiceIntent::Unknown && tokens(&transcript).len() <= tokens(&settings.name).len()+1 && hands_free {
                    report(VoiceEvent::Status("Слушаю тебя".into()));
                    if let Err(e) = speak("Слушаю тебя.", &settings) { report(VoiceEvent::Error(e)); }
                    active_until = Some(Instant::now()+Duration::from_secs(16));
                    continue;
                }
                let reply = spoken_reply(&intent);
                report(VoiceEvent::Reply(intent, reply.clone()));
                if !worker_stop.load(Ordering::Relaxed) {
                    if let Err(e) = speak(&reply, &settings) { report(VoiceEvent::Error(e)); }
                }
                active_until = None;
                if !hands_free { break; }
            }
            Ok(())
        };
        if let Err(e) = run() { send(VoiceEvent::Error(e)); }
        send(VoiceEvent::Stopped);
    });
    Session { stop, force }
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
    #[test] fn wakes_on_whole_custom_name() {
        assert!(has_wake_name("Артём, привет", "АрТёМ"));
        assert!(!has_wake_name("Я встретил артемия", "Артём"));
        assert!(!has_wake_name("Василий", ""));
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
