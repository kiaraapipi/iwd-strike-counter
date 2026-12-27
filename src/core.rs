use thiserror::Error;

#[allow(dead_code)] // Domaine V2 isolé en attendant son intégration au lot 5.
pub mod v2;

pub const FORMAT_VERSION: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BadgeRarity {
    Classic,
    UltraCollector,
    Ultimate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Badge {
    pub rank: u8,
    pub threshold: u64,
    pub name: &'static str,
    pub filename: &'static str,
    pub rarity: BadgeRarity,
}

pub static BADGES: [Badge; 19] = [
    Badge {
        rank: 1,
        threshold: 500,
        name: "Pince de désamorçage",
        filename: "iWD_01_0000500_Pince.png",
        rarity: BadgeRarity::Classic,
    },
    Badge {
        rank: 2,
        threshold: 1_000,
        name: "Mitaines",
        filename: "iWD_02_0001000_Mitaines.png",
        rarity: BadgeRarity::Classic,
    },
    Badge {
        rank: 3,
        threshold: 2_000,
        name: "Bottes tactiques",
        filename: "iWD_03_0002000_Bottes.png",
        rarity: BadgeRarity::Classic,
    },
    Badge {
        rank: 4,
        threshold: 3_000,
        name: "Béret",
        filename: "iWD_04_0003000_Beret.png",
        rarity: BadgeRarity::Classic,
    },
    Badge {
        rank: 5,
        threshold: 4_000,
        name: "Gilet tactique",
        filename: "iWD_05_0004000_Gilet.png",
        rarity: BadgeRarity::Classic,
    },
    Badge {
        rank: 6,
        threshold: 5_000,
        name: "Stabba PIG",
        filename: "iWD_06_0005000_Stabba_PIG.png",
        rarity: BadgeRarity::Classic,
    },
    Badge {
        rank: 7,
        threshold: 10_000,
        name: "Gladius",
        filename: "iWD_07_0010000_Gladius.png",
        rarity: BadgeRarity::Classic,
    },
    Badge {
        rank: 8,
        threshold: 15_000,
        name: "FAMAS",
        filename: "iWD_08_0015000_FAMAS.png",
        rarity: BadgeRarity::Classic,
    },
    Badge {
        rank: 9,
        threshold: 20_000,
        name: "Pendentif Counterspell",
        filename: "iWD_09_0020000_Counterspell.png",
        rarity: BadgeRarity::Classic,
    },
    Badge {
        rank: 10,
        threshold: 30_000,
        name: "Blason officiel",
        filename: "iWD_10_0030000_Blason.png",
        rarity: BadgeRarity::Classic,
    },
    Badge {
        rank: 11,
        threshold: 40_000,
        name: "Delicia",
        filename: "iWD_11_0040000_Delicia.png",
        rarity: BadgeRarity::Classic,
    },
    Badge {
        rank: 12,
        threshold: 50_000,
        name: "Hyoe",
        filename: "iWD_12_0050000_Hyoe.png",
        rarity: BadgeRarity::UltraCollector,
    },
    Badge {
        rank: 13,
        threshold: 100_000,
        name: "Marace",
        filename: "iWD_13_0100000_Marace.png",
        rarity: BadgeRarity::UltraCollector,
    },
    Badge {
        rank: 14,
        threshold: 200_000,
        name: "Ordo",
        filename: "iWD_14_0200000_Ordo.png",
        rarity: BadgeRarity::UltraCollector,
    },
    Badge {
        rank: 15,
        threshold: 300_000,
        name: "Gerbi",
        filename: "iWD_15_0300000_Gerbi.png",
        rarity: BadgeRarity::UltraCollector,
    },
    Badge {
        rank: 16,
        threshold: 400_000,
        name: "Milamber",
        filename: "iWD_16_0400000_Evilsmile.png",
        rarity: BadgeRarity::UltraCollector,
    },
    Badge {
        rank: 17,
        threshold: 500_000,
        name: "Zukkun",
        filename: "iWD_17_0500000_Zukkun.png",
        rarity: BadgeRarity::UltraCollector,
    },
    Badge {
        rank: 18,
        // Le nom du PNG reste un identifiant historique figé ; le seuil
        // logique ci-dessous fait foi pour le déblocage.
        threshold: 1_000_000,
        name: "Nyarace",
        filename: "iWD_18_0750000_Nyarace.png",
        rarity: BadgeRarity::UltraCollector,
    },
    Badge {
        rank: 19,
        threshold: 2_000_000,
        name: "iWD Transcendance",
        // Ne pas renommer ce fichier : les 38 PNG originaux sont inchangés.
        filename: "iWD_19_1000000_iWD_Transcendance.png",
        rarity: BadgeRarity::Ultimate,
    },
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
    // Conservé pour les futurs pouvoirs V3 ; les sons suivent les transitions du total.
    #[allow(dead_code)]
    pub milestone: Option<Milestone>,
    pub badge_index: Option<usize>,
    pub unlocked_badge: Option<usize>,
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
            badge_index: badge_index_for_total(self.total),
            unlocked_badge: unlocked_badge_for_total(self.total),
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

// Rust 1.75 refuse les lectures de la table static dans des fonctions const.
pub fn badge_index_for_total(total: u64) -> Option<usize> {
    let mut index = BADGES.len();
    while index > 0 {
        index -= 1;
        if total >= BADGES[index].threshold {
            return Some(index);
        }
    }
    None
}

pub fn badge_for_total(total: u64) -> Option<&'static Badge> {
    match badge_index_for_total(total) {
        Some(index) => Some(&BADGES[index]),
        None => None,
    }
}

pub fn unlocked_badge_for_total(total: u64) -> Option<usize> {
    let mut index = 0;
    while index < BADGES.len() {
        if BADGES[index].threshold == total {
            return Some(index);
        }
        index += 1;
    }
    None
}

pub fn highest_badge_crossed(previous_total: u64, total: u64) -> Option<usize> {
    if total <= previous_total {
        return None;
    }
    badge_index_for_total(total).filter(|index| BADGES[*index].threshold > previous_total)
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

    pub fn apply_total(&mut self, snapshot: Snapshot) {
        debug_assert_eq!(self.epoch, snapshot.epoch);
        self.counter = Counter::new(snapshot.total);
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
    fn all_nineteen_badge_boundaries_are_exact() {
        assert_eq!(BADGES.len(), 19);
        assert_eq!(badge_index_for_total(0), None);
        assert_eq!(badge_for_total(499), None);
        for (index, badge) in BADGES.iter().enumerate() {
            assert_eq!(badge.rank, index as u8 + 1);
            assert!(!badge.name.is_empty());
            assert!(!badge.filename.is_empty());
            assert_eq!(badge_index_for_total(badge.threshold), Some(index));
            assert_eq!(badge_for_total(badge.threshold), Some(badge));
            assert_eq!(unlocked_badge_for_total(badge.threshold), Some(index));
            assert_eq!(unlocked_badge_for_total(badge.threshold + 1), None);
            if index == 0 {
                assert_eq!(badge_index_for_total(badge.threshold - 1), None);
            } else {
                assert_eq!(badge_index_for_total(badge.threshold - 1), Some(index - 1));
                assert!(BADGES[index - 1].threshold < badge.threshold);
            }
        }
        assert_eq!(badge_index_for_total(999_999), Some(16));
        assert_eq!(badge_index_for_total(1_000_000), Some(17));
        assert_eq!(badge_index_for_total(1_999_999), Some(17));
        assert_eq!(badge_index_for_total(2_000_000), Some(18));
        assert_eq!(badge_index_for_total(u64::MAX), Some(18));
        assert_eq!(badge_for_total(u64::MAX).unwrap().name, "iWD Transcendance");
    }

    #[test]
    fn direct_total_jump_selects_only_the_highest_crossed_badge() {
        assert_eq!(highest_badge_crossed(0, 499), None);
        assert_eq!(highest_badge_crossed(499, 500), Some(0));
        assert_eq!(highest_badge_crossed(500, 501), None);
        assert_eq!(highest_badge_crossed(0, 1_000), Some(1));
        assert_eq!(highest_badge_crossed(0, 50_000), Some(11));
        assert_eq!(highest_badge_crossed(0, u64::MAX), Some(18));
        assert_eq!(highest_badge_crossed(1_000, 1_000), None);
        assert_eq!(highest_badge_crossed(1_000, 500), None);
    }

    #[test]
    fn badge_rarities_match_the_requested_ranks() {
        for badge in &BADGES[..11] {
            assert_eq!(badge.rarity, BadgeRarity::Classic);
        }
        for badge in &BADGES[11..18] {
            assert_eq!(badge.rarity, BadgeRarity::UltraCollector);
        }
        assert_eq!(BADGES[18].rarity, BadgeRarity::Ultimate);
        assert_eq!(BADGES[15].name, "Milamber");
        assert_eq!(BADGES[15].filename, "iWD_16_0400000_Evilsmile.png");
    }

    #[test]
    fn clicking_a_threshold_unlocks_only_that_badge() {
        let mut counter = Counter::new(499);
        let outcome = counter.register_click().unwrap();
        assert_eq!(outcome.total, 500);
        assert_eq!(outcome.badge_index, Some(0));
        assert_eq!(outcome.unlocked_badge, Some(0));

        let mut counter = Counter::new(999);
        let outcome = counter.register_click().unwrap();
        assert_eq!(outcome.total, 1_000);
        assert_eq!(outcome.badge_index, Some(1));
        assert_eq!(outcome.unlocked_badge, Some(1));
        assert_eq!(outcome.milestone, Some(Milestone::Every1000));

        let outcome = counter.register_click().unwrap();
        assert_eq!(outcome.unlocked_badge, None);
        assert_eq!(outcome.badge_index, Some(1));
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
    fn applying_a_total_replaces_unsaved_clicks_and_clears_dirty() {
        let mut state = SharedState::new(Snapshot {
            epoch: 7,
            sequence: 3,
            total: 10,
        });
        state.counter.register_click().unwrap();
        state.dirty = true;
        let applied = Snapshot {
            epoch: 7,
            sequence: 4,
            total: 499,
        };
        state.apply_total(applied);
        assert_eq!(state.counter.total(), 499);
        assert_eq!(state.epoch, 7);
        assert_eq!(state.sequence, 4);
        assert!(!state.dirty);
        assert_eq!(state.next_snapshot().unwrap(), None);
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
