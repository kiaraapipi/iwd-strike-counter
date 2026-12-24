# Visuels

## Badges de la V1, branche `feature/badges`

La table logique des **19 paliers** est définie dans `src/core.rs`. Le badge affiché est celui du plus haut palier atteint. En dessous de **500 clics**, le palier 00 n’a aucun badge et aucun nom.

| Rang | Clics | Nom | Rareté | Fichier commun à `x64/` et `x128/` |
|---:|---:|---|---|---|
| 1 | 500 | Pince de désamorçage | Classique | `iWD_01_0000500_Pince.png` |
| 2 | 1 000 | Mitaines | Classique | `iWD_02_0001000_Mitaines.png` |
| 3 | 2 000 | Bottes tactiques | Classique | `iWD_03_0002000_Bottes.png` |
| 4 | 3 000 | Béret | Classique | `iWD_04_0003000_Beret.png` |
| 5 | 4 000 | Gilet tactique | Classique | `iWD_05_0004000_Gilet.png` |
| 6 | 5 000 | Stabba PIG | Classique | `iWD_06_0005000_Stabba_PIG.png` |
| 7 | 10 000 | Gladius | Classique | `iWD_07_0010000_Gladius.png` |
| 8 | 15 000 | FAMAS | Classique | `iWD_08_0015000_FAMAS.png` |
| 9 | 20 000 | Pendentif Counterspell | Classique | `iWD_09_0020000_Counterspell.png` |
| 10 | 30 000 | Blason officiel | Classique | `iWD_10_0030000_Blason.png` |
| 11 | 40 000 | Delicia | Classique | `iWD_11_0040000_Delicia.png` |
| 12 | 50 000 | Hyoe | Ultra Collector | `iWD_12_0050000_Hyoe.png` |
| 13 | 100 000 | Marace | Ultra Collector | `iWD_13_0100000_Marace.png` |
| 14 | 200 000 | Ordo | Ultra Collector | `iWD_14_0200000_Ordo.png` |
| 15 | 300 000 | Gerbi | Ultra Collector | `iWD_15_0300000_Gerbi.png` |
| 16 | 400 000 | Milamber | Ultra Collector | `iWD_16_0400000_Evilsmile.png` |
| 17 | 500 000 | Zukkun | Ultra Collector | `iWD_17_0500000_Zukkun.png` |
| 18 | 1 000 000 | Nyarace | Ultra Collector | `iWD_18_0750000_Nyarace.png` |
| 19 | 2 000 000 | iWD Transcendance | Ultime | `iWD_19_1000000_iWD_Transcendance.png` |

- `x64/` contient les **19 PNG de 64 × 64 px** utilisés en Compact.
- `x128/` contient les **19 PNG de 128 × 128 px** utilisés en Normal.
- Les fichiers originaux sont embarqués avec `include_bytes!`, sans réencodage. `src/badges.rs` vérifie leur décodage et leurs dimensions.
- Les nombres présents dans les deux derniers noms de fichiers sont des **identifiants historiques figés**. Les seuils logiques de la table font foi : les 38 PNG originaux ne sont ni renommés ni réencodés.
- En Compact, la ligne est **badge | total | roue dentée**, centrée verticalement. En Normal, le badge **128 px** est à gauche, le total est à droite et centré verticalement sur la fenêtre, avec `CLICS` juste en dessous et une police adaptée à sa longueur ; le nom, en police réduite, occupe le bas droit.
- Les rangs **12 à 18** ont un halo blanc animé dont le rayon et l’intensité augmentent de Hyoe à Nyarace. Le rang **19** combine deux lumières roses, dont un cœur très lumineux. Les badges Classiques restent sans halo ajouté.
- Les zones utiles restent **250 × 80 px** en Compact et **360 × 202 px** en Normal. Le rendu et les halos doivent être validés interactivement sur machine.

Le protocole correspondant est [tests/ACCEPTATION-V1-BADGES.md](../../tests/ACCEPTATION-V1-BADGES.md). Les déclencheurs sonores ne font pas partie de cette branche.

## Historique v0.3

La v0.3 utilisait dix représentations abstraites créées avec des primitives `egui`, avec un cycle de **2 000 clics** en Normal uniquement. Ce cycle est remplacé par les 19 badges sur `feature/badges`. Les anciens arbitrages et limites de rendu restent consignés dans `docs/v0.3-rendering-spike.md` pour préserver l’historique de la référence validée.
