# Notes de version 1.0

## Base et statut

- Candidate `release/V1` préparée sur instruction explicite de l’utilisateur. Il s’agit d’une campagne de validation, pas d’une publication finale validée.
- La branche contient le sommet V1 de `develop` après la [PR #26](https://github.com/kiaraapipi/iwd-strike-counter/pull/26), le commit `193ac67f0ba9e64dea142dedbcbe5e28d7ca4b7b`, puis la candidate 1.0 et ses correctifs de release.
- `PACKAGE_VERSION` porte **1.0**. `Cargo.toml` et l’entrée de l’application dans `Cargo.lock` portent **1.0.0**.
- Le périmètre est uniquement V1 : `src/net.rs`, `mod net` et le code de classement LAN de la PR V2 #22 sont absents.
- Aucune fusion vers `main`, aucun tag et aucune publication ne sont créés automatiquement. Ils demanderont une validation interactive séparée.
- Les checks automatisés ne valident ni le GPU physique, ni le rendu visuel, ni la capture réelle, ni le positionnement, ni le toujours-au-dessus, ni la sortie audio, ni les ressources sur les machines cibles.

## Contenu V1 implémenté à tester

Ces éléments décrivent le code intégré. Ils ne sont pas déclarés validés sur machine avant les retours d’acceptation.

- **Badges :** les 19 badges V1, leurs seuils et leurs déclinaisons 64/128 px, avec collection remise à zéro par le Reset.
- **Reset :** le nouveau processus mécanique avec couvercle, confirmation et conservation des protections contre les remises à zéro accidentelles.
- **Sons de palier :** `homm3-levelup.wav` pour Classique, `win-battle.mp3` pour Ultra Collector et `win-scenario.mp3` pour Ultime, avec le toggle « Activer les sons de passage de palier » actif par défaut pour la session.
- **Audio du Reset :** les deux anciennes alarmes et leurs boucles sont supprimées. `Alarme-3x-atelier.wav`, qui contient déjà trois alarmes, est lu une seule fois sans boucle à l’ouverture par `open here`. Il s’arrête lors de toute fermeture effective du couvercle ou du flux Reset, notamment par `open here`, par la fermeture des Options qui referme tout le flux, et après un Reset réussi. La confirmation seule ou un Reset échoué ne demande pas son arrêt ; la lecture en cours suit son cours sans boucle.
- **Mode admin de test :** la capabilité `--allow-total-edit` est compilée sur `develop`, `feature/*` et `release/*`, mais pas sur `main`, `master` ou une source non éligible. Son activation exige toujours un `--data-dir` explicite vers un dossier jetable. Une saisie directe qui franchit un ou plusieurs paliers joue une fois le son du plus haut palier atteint. Un build précédent de `release/V1` ne peut pas activer ce mode.
- **Référence visuelle :** les acquis de la version 0.3 restent la référence, sous réserve des arbitrages V1 déjà consignés dans la roadmap et les protocoles d’acceptation.

## Correctifs après le premier test

Ces points décrivent les correctifs de release intégrés à la candidate. Ils ne sont pas déclarés validés avant les essais interactifs :

1. le tiroir du clavier mécanique commence à **y = 512 px**, **102 px plus haut**, afin de supprimer le grand vide tout en laissant `open here` entièrement visible et cliquable ;
2. la capture native reste active partout et devient l’unique source d’incrémentation, sans suspension ni ajout manuel par l’IHM, pour compter chaque clic exactement une fois ;
3. la croix et la roue ferment les Paramètres pendant la confirmation du Reset, hors écriture effective en cours ;
4. le mode admin est compilé sur les branches `develop`, `feature/*` et `release/*`, mais reste absent de `main` et `master` ;
5. les deux anciennes alarmes, leurs assets Base64 et leurs boucles sont supprimés ; `Alarme-3x-atelier.wav` est intégré avec une lecture unique et les arrêts arbitrés par `open here`, Options et Reset réussi ;
6. le protocole de test des 19 seuils et badges documente le lancement admin, le son lors d’une saisie directe et le test complémentaire par clic natif ;
7. en Normal, une bande haute largement prenable et un séparateur discret délimitent le déplacement, tandis que la zone basse reste affichage seul.

Le compteur figé signalé sous Linux n’est **pas déclaré corrigé** par ces changements. Le symptôme est compatible avec une capture evdev inactive, mais sa cause n’est pas confirmée sans les journaux et les propriétés des nœuds. Le code de capture est identique à `main` et `develop`. Un diagnostic des nœuds et des permissions est demandé avant toute modification des droits ou de la capture.

## Préparation des ressources audio et reproductibilité

Le dépôt conserve quatre enveloppes sources en Base64 et un `Cargo.lock` commité, correspondant aux trois sons de badges et à l’alarme du couvercle. Chacun des quatre jobs Linux/Windows, stable/Rust 1.75, effectue avant le cache et les checks :

1. le décodage des quatre fichiers `.b64` vers leurs noms de ressources ;
2. la vérification des quatre SHA-256 attendus, dont celui d’`Alarme-3x-atelier.wav` ;
3. `cargo metadata --locked`, qui vérifie que le lockfile commité satisfait les métadonnées sans le régénérer.

Le job Fedora 45 release effectue ces mêmes opérations dans son conteneur jetable avant ses checks. Les commandes de tests, Clippy et compilation utilisent également `--locked` : les jobs partagent ainsi la même résolution de dépendances au lieu de régénérer chacun leur lockfile. Cette préparation ne committe ni les binaires décodés ni de nouveau lockfile et ne supprime aucun `.b64`. Pour une compilation locale, il faut reproduire le décodage et la vérification des ressources, puis conserver l’option `--locked`.

## Vérifications automatisées demandées

- **Linux stable :** format Rust, shaders, scripts, tests avec décodage effectif des quatre fichiers audio embarqués, Clippy, build de release et packaging.
- **Windows stable :** syntaxe PowerShell, shaders, tests avec décodage effectif des quatre fichiers audio embarqués, Clippy, build de release et packaging.
- **Linux et Windows Rust 1.75 :** métadonnées MSRV, tests et builds de release.
- **Fedora 45 release :** format, shaders, scripts, tests et Clippy stable, vérifications Rust 1.75, build de release et packaging.

Les pushes `release/*` et les PR de release non draft déclenchent ces cinq jobs et publient les ZIP comme artefacts, sans autoriser leur fusion. Pendant la campagne, la PR #27 reste en draft pour éviter un double run et le push de la tête de release fournit le commit de test. Chaque nouvelle tête, y compris un commit de fusion avec `main`, doit obtenir son propre run vert avant acceptation.

Artefacts Actions attendus :

- `iwd-strike-counter-1.0-linux-x86_64-files` ;
- `iwd-strike-counter-1.0-windows-x86_64-files` ;
- `iwd-strike-counter-1.0-linux-fedora45-x86_64-files`.

Leur présence et leur contenu devront être contrôlés dans la section **Artifacts** du run. Un job d’upload vert ne remplace pas ce contrôle.

## Acceptation interactive restant à faire

- [ ] Contrôler les 19 paliers, les raretés, les badges, les sons admin directs et leur remise à zéro avec le nouveau build admin.
- [ ] Contrôler le tiroir compacté sans recouvrement ni grand vide, le comptage continu exactement une fois et la fermeture par croix/roue pendant le Reset.
- [ ] Contrôler la bande de déplacement Normal, son séparateur et l’absence de glissement dans la zone basse.
- [ ] Écouter chaque son de palier sur un périphérique réel, y compris après une saisie admin directe.
- [ ] Vérifier à l’oreille la lecture unique de l’alarme sans boucle, son arrêt par `open here` ou par la fermeture des Options, son arrêt après Reset réussi, et l’absence d’arrêt demandé pendant la confirmation ou après un Reset échoué.
- [ ] Exécuter `tests/ACCEPTATION-V1-BADGES.md`, puis les sections encore applicables des protocoles `tests/ACCEPTATION-LINUX.md` et `tests/ACCEPTATION-WINDOWS.md`.
- [ ] Mesurer RSS/CPU et observer le rendu sur les machines cibles, sans présumer que les cibles sont atteintes.

Aucune case n’est cochée à l’avance. `main` reste inchangé pendant cette campagne.
