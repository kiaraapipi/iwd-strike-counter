//! Historique glissant du compteur virtuel.
//!
//! Le temps monotone est la seule référence pour l'expiration en mémoire. Le
//! temps Unix est conservé dans chaque case pour le snapshot du lot 2. Les
//! appels reçoivent les deux horloges explicitement afin de rendre les changements
//! d'horloge testables sans dormir ni lire une horloge système.

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const BUCKET_SECONDS: u64 = 1;
pub const BUCKET_COUNT: usize = 3_600;
pub const WINDOW_SECONDS: u64 = BUCKET_COUNT as u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateTime {
    pub monotonic_seconds: u64,
    pub unix_seconds: i64,
}

impl RateTime {
    pub const fn new(monotonic_seconds: u64, unix_seconds: i64) -> Self {
        Self {
            monotonic_seconds,
            unix_seconds,
        }
    }
}

/// Représentation compacte `[unix_seconds, delta_virtuel_signé]` du CDC.
///
/// Le delta reste un nombre JSON, y compris au-delà de `i64`, afin de couvrir
/// tout ajustement admin entre `0` et `u64::MAX`. serde_json 1.0.107 sérialise
/// et analyse directement les entiers `i128`, sans feature supplémentaire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateBucket(pub i64, pub i128);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RateSnapshot {
    pub bucket_seconds: u64,
    pub buckets: Vec<RateBucket>,
}

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum RateError {
    #[error("le temps monotone ne peut pas reculer")]
    ClockRegression,
    #[error("le delta agrégé dans une seconde a atteint sa limite")]
    DeltaOverflow,
    #[error("la somme du taux a atteint sa limite")]
    RateOverflow,
    #[error("instantané du taux invalide : {0}")]
    InvalidSnapshot(&'static str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateChange {
    pub expired_buckets: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateInspection {
    pub expired_buckets: usize,
}

#[derive(Debug, Clone, Copy)]
struct Bucket {
    monotonic_seconds: u64,
    unix_seconds: i64,
    delta: i128,
    occupied: bool,
}

impl Bucket {
    const EMPTY: Self = Self {
        monotonic_seconds: 0,
        unix_seconds: 0,
        delta: 0,
        occupied: false,
    };
}

#[derive(Debug, Clone, Copy)]
struct RecordPreparation {
    expired_buckets: usize,
    aggregate_into_latest: bool,
    aggregated_delta: i128,
    signed_sum: i128,
}

/// Buffer circulaire à allocation fixe. Les cases vides ne sont pas sérialisées.
/// L'expiration et l'écriture parcourent au plus les cases qui sortent de la
/// fenêtre ; sur une suite d'appels, ce coût est amorti en O(1).
#[derive(Debug, Clone)]
pub struct Rate {
    buckets: Vec<Bucket>,
    next_index: usize,
    len: usize,
    signed_sum: i128,
    last_monotonic_seconds: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct RateRestore {
    pub rate: Rate,
    pub expired_buckets: usize,
}

impl Default for Rate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rate {
    pub fn new() -> Self {
        Self {
            buckets: vec![Bucket::EMPTY; BUCKET_COUNT],
            next_index: 0,
            len: 0,
            signed_sum: 0,
            last_monotonic_seconds: None,
        }
    }

    /// Reconstruit le buffer depuis les horloges Unix persistées. Les cases
    /// arrivées à exactement 3 600 secondes sont élaguées. Une horloge Unix
    /// future est refusée plutôt que de prolonger silencieusement une case.
    ///
    /// Le recalage monotone conserve l'ordre chronologique. Après un changement
    /// d'horloge ou un redémarrage, les anciennes cases peuvent être décalées
    /// vers le passé, jamais vers le futur ; leurs horloges Unix et deltas
    /// persistés restent inchangés.
    pub fn from_snapshot(snapshot: RateSnapshot, now: RateTime) -> Result<RateRestore, RateError> {
        if snapshot.bucket_seconds != BUCKET_SECONDS {
            return Err(RateError::InvalidSnapshot(
                "la durée de case doit être égale à une seconde",
            ));
        }
        if snapshot.buckets.len() > BUCKET_COUNT {
            return Err(RateError::InvalidSnapshot(
                "l'historique dépasse 3 600 cases",
            ));
        }

        let mut pending = Vec::with_capacity(snapshot.buckets.len());
        let mut retained_start = 0_usize;
        for (index, RateBucket(unix_seconds, delta)) in snapshot.buckets.into_iter().enumerate() {
            let age = i128::from(now.unix_seconds) - i128::from(unix_seconds);
            if age < 0 {
                return Err(RateError::InvalidSnapshot(
                    "une case possède une horloge Unix future",
                ));
            }
            if age >= i128::from(WINDOW_SECONDS) {
                retained_start = index + 1;
            }
            pending.push((unix_seconds, delta, age));
        }

        // Les deltas d'un état de domaine se télescopent dans l'ordre
        // chronologique. Après une inversion de l'horloge Unix, filtrer chaque
        // case indépendamment pourrait conserver deux gains et expirer seulement
        // la perte intermédiaire, puis gonfler artificiellement le taux. On
        // conserve donc toujours un suffixe : tout ce qui précède la dernière
        // case expirée est élagué par prudence, même si son âge Unix est recent.
        let expired_buckets = retained_start;
        pending.drain(..retained_start);
        let mut pending: Vec<(u64, i64, i128)> = pending
            .into_iter()
            .map(|(unix_seconds, delta, age)| {
                let desired_monotonic = now.monotonic_seconds.saturating_sub(age as u64);
                (desired_monotonic, unix_seconds, delta)
            })
            .collect();

        // En cas d'inversion due à l'horloge Unix, on recule les cases
        // anciennes au lieu d'avancer les plus récentes dans la seconde
        // courante, ce qui évite une agrégation avec de nouveaux deltas.
        let mut newer_monotonic = now.monotonic_seconds;
        for (monotonic_seconds, _, _) in pending.iter_mut().rev() {
            *monotonic_seconds = (*monotonic_seconds).min(newer_monotonic);
            newer_monotonic = *monotonic_seconds;
        }

        let mut restored = Self::new();
        for (monotonic_seconds, unix_seconds, delta) in pending {
            let signed_sum = restored
                .signed_sum
                .checked_add(delta)
                .ok_or(RateError::RateOverflow)?;
            let index = restored.len;
            restored.buckets[index] = Bucket {
                monotonic_seconds,
                unix_seconds,
                delta,
                occupied: true,
            };
            restored.next_index = (index + 1) % BUCKET_COUNT;
            restored.len += 1;
            restored.signed_sum = signed_sum;
        }
        restored.last_monotonic_seconds = Some(now.monotonic_seconds);
        Ok(RateRestore {
            rate: restored,
            expired_buckets,
        })
    }

    /// Inspecte une avance sans modifier le buffer.
    pub fn inspect(&self, time: RateTime) -> Result<RateInspection, RateError> {
        self.check_clock(time.monotonic_seconds)?;
        Ok(RateInspection {
            expired_buckets: self.count_expired(time.monotonic_seconds),
        })
    }

    /// Fait vieillir l'historique sans ajouter de delta.
    pub fn advance(&mut self, time: RateTime) -> Result<RateChange, RateError> {
        let preparation = self.prepare_record(time, 0)?;
        self.commit_expiration(time.monotonic_seconds, preparation.expired_buckets);
        self.signed_sum = preparation.signed_sum;
        Ok(RateChange {
            expired_buckets: preparation.expired_buckets,
        })
    }

    /// Ajoute un delta signé, en agrégeant les événements de la même seconde
    /// monotone. Toute erreur est détectée avant la mutation du buffer.
    pub fn record(&mut self, time: RateTime, delta: i128) -> Result<RateChange, RateError> {
        let preparation = self.prepare_record(time, delta)?;
        self.commit_expiration(time.monotonic_seconds, preparation.expired_buckets);

        if delta != 0 {
            if preparation.aggregate_into_latest {
                let index = self
                    .latest_index()
                    .expect("une case récente existe après une agrégation préparée");
                // La première horloge Unix de la seconde est conservée. Le
                // recalage monotone/Unix au chargement est fait par from_snapshot.
                self.buckets[index].delta = preparation.aggregated_delta;
            } else {
                let index = self.next_index;
                debug_assert!(!self.buckets[index].occupied);
                self.buckets[index] = Bucket {
                    monotonic_seconds: time.monotonic_seconds,
                    unix_seconds: time.unix_seconds,
                    delta,
                    occupied: true,
                };
                self.next_index = (index + 1) % BUCKET_COUNT;
                self.len += 1;
            }
        }
        self.signed_sum = preparation.signed_sum;

        Ok(RateChange {
            expired_buckets: preparation.expired_buckets,
        })
    }

    /// Vide l'historique pour une nouvelle époque et fixe sa nouvelle origine
    /// monotone. Les anciens événements sont rejetés par le domaine avant ici.
    pub fn reset(&mut self, monotonic_seconds: u64) {
        self.buckets.fill(Bucket::EMPTY);
        self.next_index = 0;
        self.len = 0;
        self.signed_sum = 0;
        self.last_monotonic_seconds = Some(monotonic_seconds);
    }

    /// Snapshot dans l'ordre chronologique monotone, du plus ancien au plus récent.
    pub fn snapshot(&self) -> RateSnapshot {
        let mut buckets = Vec::with_capacity(self.len);
        if let Some(oldest) = self.oldest_index() {
            for offset in 0..self.len {
                let index = (oldest + offset) % BUCKET_COUNT;
                let bucket = &self.buckets[index];
                debug_assert!(bucket.occupied);
                buckets.push(RateBucket(bucket.unix_seconds, bucket.delta));
            }
        }
        RateSnapshot {
            bucket_seconds: BUCKET_SECONDS,
            buckets,
        }
    }

    #[cfg(test)]
    pub fn signed_sum(&self) -> i128 {
        self.signed_sum
    }

    /// `max(0, somme)` sans division ni arrondi. La somme est additionnée avec
    /// des contrôles `i128`, puis convertie sans perte vers `u128` si positive.
    pub fn clicks_per_hour(&self) -> u128 {
        if self.signed_sum <= 0 {
            0
        } else {
            self.signed_sum as u128
        }
    }

    /// Conversion stricte prévue pour le contrat réseau du lot 3.
    pub fn try_clicks_per_hour_u64(&self) -> Result<u64, RateError> {
        u64::try_from(self.clicks_per_hour()).map_err(|_| RateError::RateOverflow)
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.len
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[cfg(test)]
    pub fn last_monotonic_seconds(&self) -> Option<u64> {
        self.last_monotonic_seconds
    }

    fn check_clock(&self, monotonic_seconds: u64) -> Result<(), RateError> {
        if let Some(last) = self.last_monotonic_seconds {
            if monotonic_seconds < last {
                return Err(RateError::ClockRegression);
            }
        }
        Ok(())
    }

    fn oldest_index(&self) -> Option<usize> {
        if self.len == 0 {
            None
        } else {
            Some((self.next_index + BUCKET_COUNT - self.len) % BUCKET_COUNT)
        }
    }

    fn latest_index(&self) -> Option<usize> {
        if self.len == 0 {
            None
        } else {
            Some((self.next_index + BUCKET_COUNT - 1) % BUCKET_COUNT)
        }
    }

    /// La fenêtre est `(now - 3600, now]` : une case expire exactement lorsque
    /// `now - timestamp == 3600`, ce qui conserve 3 600 intervalles d'une seconde.
    fn count_expired(&self, monotonic_seconds: u64) -> usize {
        let Some(mut index) = self.oldest_index() else {
            return 0;
        };
        let mut expired = 0;
        for _ in 0..self.len {
            let bucket = &self.buckets[index];
            debug_assert!(bucket.occupied);
            if monotonic_seconds.saturating_sub(bucket.monotonic_seconds) < WINDOW_SECONDS {
                break;
            }
            expired += 1;
            index = (index + 1) % BUCKET_COUNT;
        }
        expired
    }

    fn commit_expiration(&mut self, monotonic_seconds: u64, expired: usize) {
        debug_assert!(expired <= self.len);
        for _ in 0..expired {
            let index = self
                .oldest_index()
                .expect("une case à expirer possède un index");
            debug_assert!(self.buckets[index].occupied);
            self.buckets[index] = Bucket::EMPTY;
            self.len -= 1;
        }
        self.last_monotonic_seconds = Some(monotonic_seconds);
    }

    fn prepare_record(&self, time: RateTime, delta: i128) -> Result<RecordPreparation, RateError> {
        self.check_clock(time.monotonic_seconds)?;
        let mut expired_buckets = self.count_expired(time.monotonic_seconds);
        let remaining = self.len - expired_buckets;
        let aggregate_into_latest = if delta != 0 && remaining > 0 {
            let latest = self
                .latest_index()
                .expect("au moins une case reste après expiration");
            self.buckets[latest].monotonic_seconds == time.monotonic_seconds
        } else {
            false
        };
        // Un snapshot restauré peut remplir les 3 600 cases sans case expirée
        // après une inversion de l'horloge Unix. Avant d'ajouter une case, on
        // retire alors explicitement la plus ancienne au lieu d'en écraser une
        // encore occupée et de faire dépasser la capacité du buffer.
        if delta != 0 && !aggregate_into_latest && remaining == BUCKET_COUNT {
            expired_buckets += 1;
        }

        // Prévalide la somme après les expirations puis après le nouveau delta.
        // Aucune case n'est retirée si l'une de ces additions contrôlées échoue.
        let mut signed_sum = self.signed_sum;
        let mut index = self.oldest_index();
        for _ in 0..expired_buckets {
            let current = index.expect("une case à expirer possède un index");
            signed_sum = signed_sum
                .checked_sub(self.buckets[current].delta)
                .ok_or(RateError::RateOverflow)?;
            index = Some((current + 1) % BUCKET_COUNT);
        }
        signed_sum = signed_sum
            .checked_add(delta)
            .ok_or(RateError::RateOverflow)?;

        let aggregated_delta = if aggregate_into_latest {
            let latest = self
                .latest_index()
                .expect("au moins une case reste après expiration");
            self.buckets[latest]
                .delta
                .checked_add(delta)
                .ok_or(RateError::DeltaOverflow)?
        } else {
            delta
        };
        Ok(RecordPreparation {
            expired_buckets,
            aggregate_into_latest,
            aggregated_delta,
            signed_sum,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(monotonic_seconds: u64, unix_seconds: i64) -> RateTime {
        RateTime::new(monotonic_seconds, unix_seconds)
    }

    #[test]
    fn same_second_deltas_are_aggregated_in_one_bucket() {
        let mut rate = Rate::new();
        rate.record(at(10, 1_000), 2).unwrap();
        rate.record(at(10, 1_000), 3).unwrap();
        rate.record(at(10, 1_000), -1).unwrap();

        assert_eq!(rate.len(), 1);
        assert_eq!(rate.signed_sum(), 4);
        assert_eq!(rate.snapshot().buckets, vec![RateBucket(1_000, 4)]);
    }

    #[test]
    fn expiration_uses_the_exact_sixty_minute_boundary() {
        let mut rate = Rate::new();
        rate.record(at(0, 0), 10).unwrap();
        rate.record(at(10, 10), -4).unwrap();

        rate.advance(at(3_599, 3_599)).unwrap();
        assert_eq!(rate.signed_sum(), 6);
        assert_eq!(rate.clicks_per_hour(), 6);

        rate.advance(at(3_600, 3_600)).unwrap();
        assert_eq!(rate.signed_sum(), -4);
        assert_eq!(rate.clicks_per_hour(), 0);
        assert_eq!(rate.snapshot().buckets, vec![RateBucket(10, -4)]);

        rate.advance(at(3_609, 3_609)).unwrap();
        assert_eq!(rate.signed_sum(), -4);
        rate.advance(at(3_610, 3_610)).unwrap();
        assert!(rate.is_empty());
        assert_eq!(rate.signed_sum(), 0);
    }

    #[test]
    fn circular_buffer_never_overwrites_an_unexpired_bucket() {
        let mut rate = Rate::new();
        for second in 0..BUCKET_COUNT {
            rate.record(at(second as u64, second as i64), 1).unwrap();
        }
        assert_eq!(rate.len(), BUCKET_COUNT);
        assert_eq!(rate.signed_sum(), BUCKET_COUNT as i128);

        rate.record(at(3_600, 3_600), 1).unwrap();
        assert_eq!(rate.len(), BUCKET_COUNT);
        assert_eq!(rate.signed_sum(), BUCKET_COUNT as i128);
        let snapshot = rate.snapshot();
        assert_eq!(snapshot.buckets.first(), Some(&RateBucket(1, 1)));
        assert_eq!(snapshot.buckets.last(), Some(&RateBucket(3_600, 1)));
    }

    #[test]
    fn unix_clock_changes_do_not_change_monotonic_expiration() {
        let mut rate = Rate::new();
        rate.record(at(100, 1_000), 5).unwrap();
        rate.record(at(101, 900), -2).unwrap();
        rate.advance(at(102, 800)).unwrap();

        assert_eq!(rate.signed_sum(), 3);
        assert_eq!(
            rate.snapshot().buckets,
            vec![RateBucket(1_000, 5), RateBucket(900, -2)]
        );

        rate.record(at(200, 100_000), 1).unwrap();
        rate.advance(at(201, 1)).unwrap();
        assert_eq!(rate.signed_sum(), 4);
    }

    #[test]
    fn monotonic_regression_is_rejected_without_mutation() {
        let mut rate = Rate::new();
        rate.record(at(100, 1_000), 5).unwrap();
        let before = rate.snapshot();

        assert_eq!(
            rate.record(at(99, 1_001), 1),
            Err(RateError::ClockRegression)
        );
        assert_eq!(rate.snapshot(), before);
        assert_eq!(rate.signed_sum(), 5);
        assert_eq!(rate.last_monotonic_seconds(), Some(100));
    }

    #[test]
    fn negative_sum_is_clamped_only_for_the_displayed_rate() {
        let mut rate = Rate::new();
        rate.record(at(0, 0), -10).unwrap();
        assert_eq!(rate.signed_sum(), -10);
        assert_eq!(rate.clicks_per_hour(), 0);
        assert_eq!(rate.try_clicks_per_hour_u64(), Ok(0));
    }

    #[test]
    fn bucket_delta_overflow_is_atomic() {
        let mut rate = Rate::new();
        rate.record(at(0, 0), -i128::MAX).unwrap();
        rate.record(at(1, 1), i128::MAX).unwrap();
        let before = rate.snapshot();

        // La somme globale resterait valide (1), mais la case de la seconde 1
        // déborderait en passant de i128::MAX à i128::MAX + 1.
        assert_eq!(rate.record(at(1, 1), 1), Err(RateError::DeltaOverflow));
        assert_eq!(rate.snapshot(), before);
        assert_eq!(rate.signed_sum(), 0);
    }

    #[test]
    fn signed_sum_overflow_is_atomic() {
        let mut rate = Rate::new();
        rate.record(at(0, 0), i128::MAX).unwrap();
        let before = rate.snapshot();

        assert_eq!(rate.record(at(0, 0), 1), Err(RateError::RateOverflow));
        assert_eq!(rate.snapshot(), before);
        assert_eq!(rate.signed_sum(), i128::MAX);
    }

    #[test]
    fn network_conversion_rejects_a_rate_above_u64() {
        // Ce conteneur public accepte des états artificiels que `DomainState`
        // refuse à la restauration ; le test borne donc aussi la conversion.
        let mut rate = Rate::new();
        for second in 0..3 {
            rate.record(at(second, second as i64), i128::from(i64::MAX))
                .unwrap();
        }
        assert_eq!(rate.clicks_per_hour(), (3 * i128::from(i64::MAX)) as u128);
        assert_eq!(rate.try_clicks_per_hour_u64(), Err(RateError::RateOverflow));
    }

    #[test]
    fn snapshot_restore_prunes_the_exact_boundary_and_preserves_deltas() {
        let mut rate = Rate::new();
        rate.record(at(100, 1_000), 5).unwrap();
        rate.record(at(101, 1_001), -2).unwrap();
        rate.record(at(102, 1_002), 7).unwrap();

        let restored = Rate::from_snapshot(rate.snapshot(), at(5_000, 4_600)).unwrap();

        assert_eq!(restored.expired_buckets, 1);
        assert_eq!(restored.rate.len(), 2);
        assert_eq!(restored.rate.signed_sum(), 5);
        assert_eq!(restored.rate.last_monotonic_seconds(), Some(5_000));
        assert_eq!(
            restored.rate.snapshot().buckets,
            vec![RateBucket(1_001, -2), RateBucket(1_002, 7)]
        );
    }

    #[test]
    fn snapshot_restore_aggregates_the_current_second() {
        let mut rate = Rate::new();
        rate.record(at(100, 1_000), 5).unwrap();
        rate.record(at(101, 1_001), -2).unwrap();

        let mut restored = Rate::from_snapshot(rate.snapshot(), at(5_000, 1_001)).unwrap();
        restored.rate.record(at(5_000, 1_001), 3).unwrap();

        assert_eq!(restored.rate.len(), 2);
        assert_eq!(restored.rate.signed_sum(), 6);
        assert_eq!(
            restored.rate.snapshot().buckets,
            vec![RateBucket(1_000, 5), RateBucket(1_001, 1)]
        );
    }

    #[test]
    fn snapshot_restore_does_not_merge_after_a_unix_clock_reversal() {
        let snapshot = RateSnapshot {
            bucket_seconds: BUCKET_SECONDS,
            buckets: vec![RateBucket(1_000, 5), RateBucket(900, -2)],
        };
        let mut restored = Rate::from_snapshot(snapshot, at(200, 1_000)).unwrap();

        restored.rate.record(at(200, 1_000), 1).unwrap();

        assert_eq!(restored.rate.len(), 3);
        assert_eq!(restored.rate.signed_sum(), 4);
        assert_eq!(
            restored.rate.snapshot().buckets,
            vec![
                RateBucket(1_000, 5),
                RateBucket(900, -2),
                RateBucket(1_000, 1)
            ]
        );
    }

    #[test]
    fn unix_reversal_restore_keeps_a_chronological_suffix() {
        let maximum = i128::from(u64::MAX);
        let snapshot = RateSnapshot {
            bucket_seconds: BUCKET_SECONDS,
            buckets: vec![
                RateBucket(1_000, maximum),
                RateBucket(0, -maximum),
                RateBucket(1_000, maximum),
            ],
        };
        let restored = Rate::from_snapshot(snapshot, at(4_000, 4_000)).unwrap();

        // La case intermédiaire est expirée. La première, plus ancienne dans
        // l'ordre chronologique, est aussi élaguée pour ne pas additionner deux
        // gains sans la perte qui les sépare.
        assert_eq!(restored.expired_buckets, 2);
        assert_eq!(restored.rate.signed_sum(), maximum);
        assert_eq!(
            restored.rate.snapshot().buckets,
            vec![RateBucket(1_000, maximum)]
        );
        assert_eq!(restored.rate.try_clicks_per_hour_u64(), Ok(u64::MAX));
    }

    #[test]
    fn full_restored_buffer_drops_the_oldest_bucket_before_overwriting() {
        let snapshot = RateSnapshot {
            bucket_seconds: BUCKET_SECONDS,
            buckets: (0..BUCKET_COUNT)
                .map(|value| RateBucket(1_000, value as i128))
                .collect(),
        };
        let mut restored = Rate::from_snapshot(snapshot, at(10_000, 1_000)).unwrap();
        assert_eq!(restored.rate.len(), BUCKET_COUNT);

        let change = restored.rate.record(at(10_001, 1_001), 7).unwrap();

        assert_eq!(change.expired_buckets, 1);
        assert_eq!(restored.rate.len(), BUCKET_COUNT);
        assert_eq!(
            restored.rate.signed_sum(),
            (0..BUCKET_COUNT).map(|value| value as i128).sum::<i128>() + 7
        );
        let snapshot = restored.rate.snapshot();
        assert_eq!(snapshot.buckets.first(), Some(&RateBucket(1_000, 1)));
        assert_eq!(snapshot.buckets.last(), Some(&RateBucket(1_001, 7)));
    }

    #[test]
    fn snapshot_restore_rejects_invalid_shapes_and_future_unix_time() {
        let wrong_duration = RateSnapshot {
            bucket_seconds: 2,
            buckets: Vec::new(),
        };
        assert!(matches!(
            Rate::from_snapshot(wrong_duration, at(0, 0)),
            Err(RateError::InvalidSnapshot(_))
        ));

        let future = RateSnapshot {
            bucket_seconds: BUCKET_SECONDS,
            buckets: vec![RateBucket(1_001, 1)],
        };
        assert!(matches!(
            Rate::from_snapshot(future, at(100, 1_000)),
            Err(RateError::InvalidSnapshot(_))
        ));

        let too_many = RateSnapshot {
            bucket_seconds: BUCKET_SECONDS,
            buckets: vec![RateBucket(0, 1); BUCKET_COUNT + 1],
        };
        assert!(matches!(
            Rate::from_snapshot(too_many, at(0, 0)),
            Err(RateError::InvalidSnapshot(_))
        ));
    }

    #[test]
    fn delta_json_preserves_legacy_numbers_and_roundtrips_extended_values() {
        let legacy = RateBucket(1_000, 4);
        let encoded = serde_json::to_string(&legacy).unwrap();
        assert_eq!(encoded, "[1000,4]");
        assert_eq!(
            serde_json::from_str::<RateBucket>(&encoded).unwrap(),
            legacy
        );

        for delta in [
            i128::from(u64::MAX),
            -i128::from(u64::MAX),
            i128::from(u64::MAX) * 2,
        ] {
            let bucket = RateBucket(1_000, delta);
            let encoded = serde_json::to_string(&bucket).unwrap();
            assert_eq!(encoded, format!("[1000,{delta}]"));
            assert_eq!(
                serde_json::from_str::<RateBucket>(&encoded).unwrap(),
                bucket
            );
        }
    }

    #[test]
    fn delta_json_rejects_strings_noncanonical_numbers_and_i128_overflow() {
        for encoded in ["[1000,\"4\"]", "[1000,+1]", "[1000,01]", "[1000, 1.0]"] {
            assert!(serde_json::from_str::<RateBucket>(encoded).is_err());
        }

        let overflow = format!("[1000,{}0]", i128::MAX);
        assert!(serde_json::from_str::<RateBucket>(&overflow).is_err());
    }

    #[test]
    fn reset_clears_history_and_establishes_a_new_clock_origin() {
        let mut rate = Rate::new();
        rate.record(at(10, 100), 20).unwrap();
        rate.reset(50);

        assert!(rate.is_empty());
        assert_eq!(rate.signed_sum(), 0);
        assert_eq!(rate.last_monotonic_seconds(), Some(50));
        assert_eq!(rate.record(at(49, 101), 1), Err(RateError::ClockRegression));
        rate.record(at(50, 101), 1).unwrap();
        assert_eq!(rate.clicks_per_hour(), 1);
    }
}
