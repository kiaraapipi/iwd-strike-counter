use crate::core::Milestone;

pub trait AudioPlayer {
    fn play(&mut self, milestone: Milestone);
}

#[derive(Debug, Default)]
pub struct DisabledAudio;

impl AudioPlayer for DisabledAudio {
    fn play(&mut self, milestone: Milestone) {
        match milestone {
            Milestone::Every1000 => {}
            Milestone::Every10000 => {}
        }
    }
}
