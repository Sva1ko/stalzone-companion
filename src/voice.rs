#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceIntent {
    SplitLoot { amount: u64, players: u64 },
    Help,
    Unknown,
}

/// Parses recognized Russian text into safe, deterministic local actions.
/// The speech recognizer will feed its transcript into this module.
pub fn parse_intent(text: &str) -> VoiceIntent {
    let normalized = text.to_lowercase().replace('ё', "е");
    if normalized.contains("помощь") || normalized.contains("что ты умеешь") {
        return VoiceIntent::Help;
    }

    let players = if normalized.contains("на двоих")
        || normalized.contains("на двух")
        || normalized.contains("на 2")
        || normalized.contains("пополам")
    {
        Some(2)
    } else if normalized.contains("на троих")
        || normalized.contains("на трех")
        || normalized.contains("на 3")
    {
        Some(3)
    } else if normalized.contains("на четверых") || normalized.contains("на 4") {
        Some(4)
    } else {
        None
    };

    let Some(players) = players else { return VoiceIntent::Unknown; };

    // Accept a clearly spoken integer amount only; ambiguous values are not guessed.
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
    if players == 0 { return None; }
    Some((total / players, total % players))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_split_two() {
        assert_eq!(parse_intent("СТАЛ раздели 800000 на двоих"),
            VoiceIntent::SplitLoot { amount: 800000, players: 2 });
    }

    #[test]
    fn parses_split_three() {
        assert_eq!(parse_intent("раздели 1500000 на троих"),
            VoiceIntent::SplitLoot { amount: 1500000, players: 3 });
    }

    #[test]
    fn does_not_guess_ambiguous_request() {
        assert_eq!(parse_intent("раздели добычу"), VoiceIntent::Unknown);
    }
}
