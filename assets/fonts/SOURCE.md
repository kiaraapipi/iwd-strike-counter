# Polices Lato embarquées

## Provenance

- Projet : **Lato**, par Łukasz Dziedzic.
- Source : dépôt `google/fonts`, dossier `ofl/lato`.
- Commit de référence : `ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9`.
- Licence : **SIL Open Font License 1.1**, reproduite dans `OFL.txt`.
- Métadonnées d’origine : `METADATA.pb`.
- Version des fontes : **2.015**.

Urls de référence :

- https://github.com/google/fonts/tree/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl/lato
- https://raw.githubusercontent.com/google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl/lato/OFL.txt
- https://raw.githubusercontent.com/google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl/lato/METADATA.pb

## Fichiers et empreintes

| Fichier | Graisse `OS/2.usWeightClass` | Taille décodée | SHA-256 |
| --- | ---: | ---: | --- |
| `Lato-Regular.ttf` | 400 | 656 568 octets | `d636e4683231f931eda222d588e944d082bfd3bdba02f928bee461c0f185b251` |
| `Lato-Bold.ttf` | 700 | 656 544 octets | `8a0aace75d33794eece4b28187bfc1df0bbd2888b5d8a56e01788c8d65d16be1` |
| `Lato-ExtraBold.ttf` | 800 | 613 920 octets | `61018de62bdaf90d4ac80b1d53c5c130756c8e9219aea3d2773fc9bd5869af97` |
| `Lato-Black.ttf` | 900 | 664 748 octets | `808c62839c62dbce7de689af7603666fc7f8b81e0df537d8a5212c87580d4337` |

Les fichiers `.ttf.base64` sont les encodages Base64 des quatre TTF ci-dessus. `build.rs` les décode dans `OUT_DIR/fonts` à la compilation, vérifie leur taille, leur signature TrueType et leur classe de graisse, puis `src/fonts.rs` les incorpore avec `include_bytes!`. Aucun décodage n’a lieu au démarrage et aucune police n’est téléchargée par l’application.

## Vérifications typographiques effectuées

- Les quatre fichiers sont statiques et ne contiennent pas de table de variation `fvar`.
- Dans les quatre graisses, les chiffres `0` à `9` ont une avance de **1 160 unités pour 2 000 unités/em**, soit **0,58 em**. Leur alignement tabulaire est donc naturel.
- Le glyphe **✓ U+2713 est absent** des quatre fichiers. La coche de l’interface est donc tracée vectoriellement, sans police de secours.
- Les caractères utilisés par l’interface échantillonnée, dont l’espace fine insécable U+202F et l’ellipse U+2026, sont présents.
- Repli des graisses validé : **650→700, 750→800, 850→900, 950→900**.

## Distribution

Conserver `OFL.txt`, `SOURCE.md` et `METADATA.pb` avec les paquets et les sources. Les noms réservés définis par la licence ne sont pas utilisés pour présenter une version modifiée des fontes : les fichiers embarqués sont inchangés.
