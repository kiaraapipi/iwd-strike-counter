use crate::core::BadgeRarity;
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink};
use std::io::Cursor;

const CLASSIC_SOUND: &[u8] = include_bytes!("../assets/sounds/homm3-levelup.wav");
const ULTRA_COLLECTOR_SOUND: &[u8] = include_bytes!("../assets/sounds/win-battle.mp3");
const ULTIMATE_SOUND: &[u8] = include_bytes!("../assets/sounds/win-scenario.mp3");
const COVER_ALARM_SOUND: &[u8] = include_bytes!("../assets/sounds/Alarme-3x-atelier.wav");

pub struct SoundBoard {
    handle: Option<OutputStreamHandle>,
    tier_enabled: bool,
    tier_sinks: Vec<Sink>,
    cover_alarm_sink: Option<Sink>,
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
                cover_alarm_sink: None,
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
            cover_alarm_sink: None,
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
        if let Some(sink) = self.play(bytes, label) {
            self.tier_sinks.push(sink);
        }
    }

    fn stop_tier_sounds(&mut self) {
        for sink in self.tier_sinks.drain(..) {
            sink.stop();
        }
    }

    pub fn play_cover_alarm(&mut self) {
        self.stop_cover_alarm();
        if let Some(sink) = self.play(COVER_ALARM_SOUND, "alarme du couvercle") {
            self.cover_alarm_sink = Some(sink);
        }
    }

    pub fn stop_cover_alarm(&mut self) {
        if let Some(sink) = self.cover_alarm_sink.take() {
            sink.stop();
        }
    }

    fn play(&self, bytes: &'static [u8], label: &str) -> Option<Sink> {
        let handle = self.handle.as_ref()?;
        let sink = match Sink::try_new(handle) {
            Ok(sink) => sink,
            Err(error) => {
                eprintln!("Impossible de jouer {label} : {error}");
                return None;
            }
        };
        let decoder = match Decoder::new(Cursor::new(bytes)) {
            Ok(decoder) => decoder,
            Err(error) => {
                eprintln!("Impossible de décoder {label} : {error}");
                sink.stop();
                return None;
            }
        };
        sink.append(decoder);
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
    fn embedded_cover_alarm_has_a_riff_wave_header() {
        assert!(COVER_ALARM_SOUND.starts_with(b"RIFF"));
        assert_eq!(&COVER_ALARM_SOUND[8..12], b"WAVE");
    }

    #[test]
    fn embedded_mp3s_have_a_valid_header() {
        for bytes in [ULTRA_COLLECTOR_SOUND, ULTIMATE_SOUND] {
            assert!(looks_like_mp3(bytes));
        }
    }

    #[test]
    fn embedded_sounds_decode_to_nonempty_samples() {
        for (label, bytes) in [
            ("Classique", CLASSIC_SOUND),
            ("Ultra Collector", ULTRA_COLLECTOR_SOUND),
            ("Ultime", ULTIMATE_SOUND),
            ("Alarme du couvercle", COVER_ALARM_SOUND),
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
        board.set_tier_enabled(false);
        assert!(!board.tier_enabled());
        board.set_tier_enabled(true);
        board.play_tier(BadgeRarity::Ultimate);
        board.play_cover_alarm();
        board.stop_cover_alarm();
        assert!(board.tier_sinks.is_empty());
        assert!(board.cover_alarm_sink.is_none());
        assert!(board.handle.is_none());
        assert!(board._stream.is_none());
    }
}
