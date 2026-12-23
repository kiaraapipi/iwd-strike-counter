use thiserror::Error;

pub const FORMAT_VERSION: u16 = 1;
pub const VISUAL_INTERVAL: u64 = 2_000;
pub const VISUAL_NAMES: [&str; 10] = [
    "Béret",
    "Counter Spell",
    "Pince de defuse",
    "Stubba",
    "Épée",
    "FAMAS",
    "Logo I Will Deny",
    "Patch iWD",
    "San Paro",
    "Delicia",
];

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum CounterError {
    #[error("le compteur total a atteint sa limite")]
    TotalOverflow,
    #[error("le numéro de séquence a atteint sa limite")]
    SequenceOverflow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Milestone {
    Every1000,
    Every10000,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClickOutcome {
    pub total: u64,
    pub milestone: Option<Milestone>,
    pub visual_index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snapshot {
    pub epoch: u128,
    pub sequence: u64,
    pub total: u64,
}

#[derive(Debug, Clone)]
pub struct Counter {
    total: u64,
}

impl Counter {
    pub const fn new(total: u64) -> Self {
        Self { total }
    }

    pub const fn total(&self) -> u64 {
        self.total
    }

    pub fn register_click(&mut self) -> Result<ClickOutcome, CounterError> {
        self.total = self
            .total
            .checked_add(1)
            .ok_or(CounterError::TotalOverflow)?;
        Ok(ClickOutcome {
            total: self.total,
            milestone: milestone_for_total(self.total),
            visual_index: visual_index(self.total),
        })
    }
}

pub const fn milestone_for_total(total: u64) -> Option<Milestone> {
    if total == 0 {
        return None;
    }
    if total % 10_000 == 0 {
        Some(Milestone::Every10000)
    } else if total % 1_000 == 0 {
        Some(Milestone::Every1000)
    } else {
        None
    }
}

pub const fn visual_index(total: u64) -> usize {
    ((total / VISUAL_INTERVAL) % VISUAL_NAMES.len() as u64) as usize
}

pub const fn visual_name(total: u64) -> &'static str {
    VISUAL_NAMES[visual_index(total)]
}

#[derive(Debug, Clone)]
pub struct SharedState {
    pub counter: Counter,
    pub epoch: u128,
    pub sequence: u64,
    pub dirty: bool,
}

impl SharedState {
    pub fn new(snapshot: Snapshot) -> Self {
        Self {
            counter: Counter::new(snapshot.total),
            epoch: snapshot.epoch,
            sequence: snapshot.sequence,
            dirty: false,
        }
    }

    pub fn next_snapshot(&mut self) -> Result<Option<Snapshot>, CounterError> {
        if !self.dirty {
            return Ok(None);
        }
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or(CounterError::SequenceOverflow)?;
        self.dirty = false;
        Ok(Some(Snapshot {
            epoch: self.epoch,
            sequence: self.sequence,
            total: self.counter.total(),
        }))
    }

    pub fn mark_save_failed(&mut self) {
        self.dirty = true;
    }

    pub fn apply_reset(&mut self, snapshot: Snapshot) {
        self.counter = Counter::new(snapshot.total);
        self.epoch = snapshot.epoch;
        self.sequence = snapshot.sequence;
        self.dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_and_right_share_one_total() {
        let mut counter = Counter::new(41);
        let left = counter.register_click().unwrap();
        let right = counter.register_click().unwrap();
        assert_eq!(left.total, 42);
        assert_eq!(right.total, 43);
        assert_eq!(counter.total(), 43);
    }

    #[test]
    fn milestone_1000_fires_once_at_the_boundary() {
        assert_eq!(milestone_for_total(999), None);
        assert_eq!(milestone_for_total(1_000), Some(Milestone::Every1000));
        assert_eq!(milestone_for_total(1_001), None);
        assert_eq!(milestone_for_total(2_000), Some(Milestone::Every1000));
    }

    #[test]
    fn milestone_10000_has_priority() {
        assert_eq!(milestone_for_total(9_999), None);
        assert_eq!(milestone_for_total(10_000), Some(Milestone::Every10000));
        assert_eq!(milestone_for_total(100_000), Some(Milestone::Every10000));
    }

    #[test]
    fn zero_has_no_milestone() {
        assert_eq!(milestone_for_total(0), None);
    }

    #[test]
    fn visual_cycle_matches_the_validated_boundaries() {
        assert_eq!(visual_index(0), 0);
        assert_eq!(visual_index(1_999), 0);
        assert_eq!(visual_index(2_000), 1);
        assert_eq!(visual_name(2_000), "Counter Spell");
        assert_eq!(visual_index(15_999), 7);
        assert_eq!(visual_index(16_000), 8);
        assert_eq!(visual_index(17_999), 8);
        assert_eq!(visual_index(18_000), 9);
        assert_eq!(visual_name(18_000), "Delicia");
        assert_eq!(visual_index(19_999), 9);
        assert_eq!(visual_index(20_000), 0);
        assert_eq!(visual_name(20_000), "Béret");
        assert_eq!(milestone_for_total(2_000), Some(Milestone::Every1000));
        assert_eq!(milestone_for_total(10_000), Some(Milestone::Every10000));
    }

    #[test]
    fn total_overflow_is_rejected() {
        let mut counter = Counter::new(u64::MAX);
        assert_eq!(counter.register_click(), Err(CounterError::TotalOverflow));
        assert_eq!(counter.total(), u64::MAX);
    }

    #[test]
    fn grouped_save_snapshot_only_advances_when_dirty() {
        let snapshot = Snapshot {
            epoch: 7,
            sequence: 3,
            total: 10,
        };
        let mut state = SharedState::new(snapshot);
        assert_eq!(state.next_snapshot().unwrap(), None);
        state.counter.register_click().unwrap();
        state.dirty = true;
        let next = state.next_snapshot().unwrap().unwrap();
        assert_eq!(
            next,
            Snapshot {
                epoch: 7,
                sequence: 4,
                total: 11
            }
        );
        assert!(!state.dirty);
    }

    #[test]
    fn clicks_during_a_save_remain_dirty() {
        let snapshot = Snapshot {
            epoch: 7,
            sequence: 3,
            total: 10,
        };
        let mut state = SharedState::new(snapshot);
        state.counter.register_click().unwrap();
        state.dirty = true;
        let _in_flight = state.next_snapshot().unwrap().unwrap();
        state.counter.register_click().unwrap();
        state.dirty = true;
        let next = state.next_snapshot().unwrap().unwrap();
        assert_eq!(next.total, 12);
        assert_eq!(next.sequence, 5);
    }
}
