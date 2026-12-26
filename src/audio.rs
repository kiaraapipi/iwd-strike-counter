use crate::core::BadgeRarity;
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use std::io::Cursor;

const CLASSIC_SOUND: &[u8] = include_bytes!("../assets/sounds/homm3-levelup.wav");
const ULTRA_COLLECTOR_SOUND: &[u8] = include_bytes!("../assets/sounds/win-battle.mp3");
const ULTIMATE_SOUND: &[u8] = include_bytes!("../assets/sounds/win-scenario.mp3");
const ALARM_SOUND: &[u8] = include_bytes!("../assets/sounds/reset-cover-alarm.mp3");
const ALARM_LOOP_COUNT: usize = 3;

pub struct SoundBoard {
    handle: Option<OutputStreamHandle>,
    tier_enabled: bool,
    tier_sinks: Vec<Sink>,
    alarm: Option<Sink>,
    // Garder le flux après les sinks : ceux-ci sont ainsi arrêtés avant lui.
    _stream: Option<OutputStream>,
}

impl SoundBoard {
    pub fn new() -> Self {
        match OutputStream::try_default() {
            Ok((stream, handle)) => Self {
                handle: Some(handle),
                tier_enabled: true,
                tier_sinks: Vec::new(),
                alarm: None,
                _stream: Some(stream),
            },
            Err(error) => {
                eprintln!("Audio désactivé, périphérique de sortie indisponible : {error}");
                Self::silent()
            }
        }
    }

    fn silent() -> Self {
        Self {
            handle: None,
            tier_enabled: true,
            tier_sinks: Vec::new(),
            alarm: None,
            _stream: None,
        }
    }

    pub fn tier_enabled(&self) -> bool {
        self.tier_enabled
    }

    pub fn set_tier_enabled(&mut self, enabled: bool) {
        self.tier_enabled = enabled;
        if !enabled {
            self.stop_tier_sounds();
        }
    }

    pub fn play_tier(&mut self, rarity: BadgeRarity) {
        if !self.tier_enabled {
            return;
        }
        self.tier_sinks.retain(|sink| !sink.empty());
        let (label, bytes) = tier_sound(rarity);
        if let Some(sink) = self.play(bytes, label, 1) {
            self.tier_sinks.push(sink);
        }
    }

    pub fn start_alarm(&mut self) {
        self.stop_alarm();
        let sink = self.play(ALARM_SOUND, "alarme du Reset", ALARM_LOOP_COUNT);
        self.alarm = sink;
    }

    pub fn stop_alarm(&mut self) {
        if let Some(sink) = self.alarm.take() {
            sink.stop();
        }
    }

    pub fn let_alarm_finish(&mut self) {
        if let Some(sink) = self.alarm.take() {
            sink.detach();
        }
    }

    fn stop_tier_sounds(&mut self) {
        for sink in self.tier_sinks.drain(..) {
            sink.stop();
        }
    }

    fn play(&self, bytes: &'static [u8], label: &str, repetitions: usize) -> Option<Sink> {
        let handle = self.handle.as_ref()?;
        let sink = match Sink::try_new(handle) {
            Ok(sink) => sink,
            Err(error) => {
                eprintln!("Impossible de jouer {label} : {error}");
                return None;
            }
        };
        // Chaque décodage est ajouté à la file du même Sink : les répétitions
        // sont séquentielles, sans chevauchement ni nouveau départ après Reset.
        for _ in 0..repetitions {
            match Decoder::new(Cursor::new(bytes)) {
                Ok(decoder) => sink.append(decoder),
                Err(error) => {
                    eprintln!("Impossible de décoder {label} : {error}");
                    sink.stop();
                    return None;
                }
            }
        }
        Some(sink)
    }
}

impl Default for SoundBoard {
    fn default() -> Self {
        Self::new()
    }
}

fn tier_sound(rarity: BadgeRarity) -> (&'static str, &'static [u8]) {
    match rarity {
        BadgeRarity::Classic => ("son Classique", CLASSIC_SOUND),
        BadgeRarity::UltraCollector => ("son Ultra Collector", ULTRA_COLLECTOR_SOUND),
        BadgeRarity::Ultimate => ("son Ultime", ULTIMATE_SOUND),
    }
}

#[cfg(test)]
fn looks_like_mp3(bytes: &[u8]) -> bool {
    if bytes.starts_with(b"ID3") {
        return bytes.len() > 10;
    }
    bytes.len() >= 2 && bytes[0] == 0xff && (bytes[1] & 0xe0) == 0xe0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_wav_has_a_riff_wave_header() {
        assert!(CLASSIC_SOUND.starts_with(b"RIFF"));
        assert_eq!(&CLASSIC_SOUND[8..12], b"WAVE");
    }

    #[test]
    fn embedded_mp3s_have_a_valid_header() {
        for bytes in [ULTRA_COLLECTOR_SOUND, ULTIMATE_SOUND, ALARM_SOUND] {
            assert!(looks_like_mp3(bytes));
        }
    }

    #[test]
    fn alarm_is_limited_to_three_plays() {
        assert_eq!(ALARM_LOOP_COUNT, 3);
        assert!(looks_like_mp3(ALARM_SOUND));
    }

    #[test]
    fn embedded_sounds_decode_to_nonempty_samples() {
        for (label, bytes) in [
            ("Classique", CLASSIC_SOUND),
            ("Ultra Collector", ULTRA_COLLECTOR_SOUND),
            ("Ultime", ULTIMATE_SOUND),
            ("alarme du Reset", ALARM_SOUND),
        ] {
            let decoder = Decoder::new(Cursor::new(bytes))
                .unwrap_or_else(|error| panic!("Décodage impossible pour {label} : {error}"));
            let samples = decoder.count();
            assert!(samples > 0, "aucun échantillon décodé pour {label}");
        }
    }

    #[test]
    fn rarity_maps_to_the_requested_sound() {
        assert_eq!(
            tier_sound(BadgeRarity::Classic),
            ("son Classique", CLASSIC_SOUND)
        );
        assert_eq!(
            tier_sound(BadgeRarity::UltraCollector),
            ("son Ultra Collector", ULTRA_COLLECTOR_SOUND)
        );
        assert_eq!(
            tier_sound(BadgeRarity::Ultimate),
            ("son Ultime", ULTIMATE_SOUND)
        );
    }

    #[test]
    fn silent_board_is_safe_without_an_output_device() {
        let mut board = SoundBoard::silent();
        assert!(board.tier_enabled());
        board.play_tier(BadgeRarity::Classic);
        board.start_alarm();
        board.stop_alarm();
        board.start_alarm();
        board.let_alarm_finish();
        board.set_tier_enabled(false);
        assert!(!board.tier_enabled());
        board.set_tier_enabled(true);
        board.play_tier(BadgeRarity::Ultimate);
        assert!(board.tier_sinks.is_empty());
        assert!(board.alarm.is_none());
        assert!(board.handle.is_none());
        assert!(board._stream.is_none());
    }
}
