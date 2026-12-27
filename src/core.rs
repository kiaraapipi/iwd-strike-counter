pub mod v2;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn badge_table_preserves_ranks_thresholds_and_historical_filenames() {
        assert_eq!(BADGES.len(), 19);
        for (index, badge) in BADGES.iter().enumerate() {
            assert_eq!(badge.rank, index as u8 + 1);
            assert!(!badge.name.is_empty());
            assert!(!badge.filename.is_empty());
            if index > 0 {
                assert!(BADGES[index - 1].threshold < badge.threshold);
            }
        }
        assert_eq!(BADGES[0].threshold, 500);
        assert_eq!(BADGES[17].threshold, 1_000_000);
        assert_eq!(BADGES[17].filename, "iWD_18_0750000_Nyarace.png");
        assert_eq!(BADGES[18].threshold, 2_000_000);
        assert_eq!(BADGES[18].filename, "iWD_19_1000000_iWD_Transcendance.png");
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
}
