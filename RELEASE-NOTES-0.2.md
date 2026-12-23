# Notes de version 0.2

## Base et statut

- Candidate de test **0.2**, selon la règle convenue : le premier chiffre est le majeur, le second est le mineur incrémenté à chaque test. La version **1.0** ne sera préparée que sur demande explicite après de nombreux essais.
- `PACKAGE_VERSION` fixe le nom utilisateur et des artefacts à **0.2**. Cargo exige une version semver complète : `Cargo.toml` porte **0.2.0** en interne. La CI vérifie que la métadonnée Cargo correspond à `${PACKAGE_VERSION}.0`, tandis que l’aide, les notes et les ZIP conservent **0.2**.
- `release/0.2` est créée depuis `develop` au commit `0a517aadcac057bf40f464ae26296e03c8e346b5`, qui intègre la [PR #11](https://github.com/kiaraapipi/iwd-strike-counter/pull/11). Le commit de préparation de la release est `ebb01727335422c79cd017b478a08f43b74e0c17`.
- Les correctifs sont portés par `bugfix/0.2-counter-window-fixes`, créée depuis cette release, puis soumis à une PR vers `release/0.2`. Ils ne sont pas une nouvelle fonctionnalité et ne doivent pas être fusionnés directement dans `main` ou `develop`.
- La PR de `release/0.2` vers `main` doit rester en **draft** pendant les essais. Ne la fusionner ni dans `main` ni dans `develop` sans validation interactive explicite.
- L’environnement local de rédaction ne contient ni compilateur Rust, ni session graphique, ni périphériques d’entrée exposés. **La copie locale n’a donc pas été compilée ni exécutée.** Les checks Format, Linux et Windows de la PR sont requis, puis les essais réels restent à faire.
- Les éléments ci-dessous sont des constats de code et de configuration. Ils ne constituent pas une validation du rendu, du comptage physique, du glissement ou du « toujours au-dessus ».

## Correctifs écrits dans le code

- Interface normale agrandie de **25 %** dans toutes les directions : bases logiques **168 × 96**, **168 × 112** et **168 × 208 points**, avec cibles **210 × 120**, **210 × 140** et **210 × 260 pixels à l’échelle 1**. Le mode compact/normal demandé séparément n’est pas inclus dans cette candidate.
- Layout adaptatif avec un compteur minimal de **54 points logiques** lorsque la hauteur disponible le permet. Sous X11/XWayland et Windows, le panneau reste attaché au-dessus dans la même viewport. Sous Wayland natif, un repli intégré est utilisé pour ne pas masquer le compteur par une seconde fenêtre native.
- La roue dentée, la croix, le total et Reset doivent rester accessibles pendant l’ouverture et la fermeture des Options. La transition conservée est de **180 ms**, avec une roue rose inclinée de **35°** et le Reset aux couleurs `#C8283C`, `#E8374E` et `#FF7E92`.
- Le total est incrémenté dans les threads de capture, sous le mutex de `SharedState`, avant la notification à egui. La boucle graphique lit l’état partagé et joue les jalons, mais ne conditionne plus l’enregistrement des clics. L’ouverture des Options ne suspend pas la capture ; seul le Reset ou l’arrêt le fait.
- Sous Linux, `--window-backend auto|x11|wayland` sélectionne le backend. `auto` privilégie X11/XWayland si `DISPLAY` est disponible, sinon Wayland natif. Le glissement et l’interrupteur de superposition sont désactivés dans le chemin Wayland natif, avec une mention explicite des limites et de la règle KWin `keepAbove`.
- Sous X11 et Windows, la demande `WindowLevel::AlwaysOnTop` est conservée. **Le défaut « toujours au-dessus » n’est pas déclaré corrigé sans essai réel** : les autres fenêtres peuvent encore passer devant le compteur.
- Le script de packaging conserve `ROADMAP-V1.md` dans les ZIP, en plus du README, des notes et du protocole de la plateforme.

## Contenus des artefacts Actions

Les artefacts attendus sont nommés :

- `iwd-strike-counter-0.2-linux-x86_64-files` ;
- `iwd-strike-counter-0.2-windows-x86_64-files`.

Chaque artefact Actions contient le ZIP versionné de la plateforme et son fichier `.zip.sha256`. L’artefact Actions est lui-même téléchargé dans une enveloppe ZIP qu’il faut extraire une première fois. Un job d’upload vert ne prouve pas le contenu des ZIP : il faut les télécharger et les inspecter.

Le ZIP Linux contient le binaire `iwd-clicker-counter`, le README, la roadmap, ces notes, le protocole Linux, les scripts de gestion de l’accès aux souris et de mesure, la règle udev et un `SHA256SUMS.txt` interne.

Le ZIP Windows contient `iwd-clicker-counter.exe`, le README, la roadmap, ces notes, le protocole Windows et un `SHA256SUMS.txt` interne.

Avant le packaging, chaque binaire doit répondre à `--help` avec la version `0.2` et la mention `300, 5 min`. Si ce contrôle échoue, le job échoue et aucun artefact n’est déposé. Le build Linux utilise `ubuntu-latest`, pas Bazzite ; sa compatibilité avec la machine Bazzite doit être observée. Le build Windows utilise `windows-latest`. Aucun mécanisme de signature des binaires n’est ajouté, et aucune clé, aucun trousseau et aucune sauvegarde réelle ne sont inclus.

## Télécharger et vérifier

1. Ouvrir le run de la PR de release, puis sa section **Artifacts**.
2. Télécharger uniquement les artefacts `0.2` correspondant à la plateforme à tester.
3. Extraire l’enveloppe Actions pour obtenir le ZIP versionné et son empreinte.
4. Vérifier le ZIP avant de l’extraire, puis vérifier le manifeste interne après extraction.

Sous Linux, dans le dossier contenant le ZIP et son empreinte :

```bash
sha256sum -c iwd-strike-counter-0.2-linux-x86_64.zip.sha256
```

Sous Windows, dans PowerShell :

```powershell
Get-Content .\iwd-strike-counter-0.2-windows-x86_64.zip.sha256
Get-FileHash -Algorithm SHA256 .\iwd-strike-counter-0.2-windows-x86_64.zip
```

Comparer les deux empreintes affichées. Après extraction du ZIP versionné, vérifier aussi son manifeste interne depuis sa racine :

```bash
sha256sum -c SHA256SUMS.txt
```

Sous Windows, comparer chaque fichier avec les empreintes de ce manifeste dans PowerShell.

## Essais interactifs demandés

### Interface, Options et comptage

- [ ] Relevé des dimensions fermées **210 × 120**, panneau **210 × 140** et vue ouverte **210 × 260** à l’échelle 1, puis avec la mise à l’échelle réelle de Plasma ou Windows.
- [ ] Coins arrondis réellement transparents, sans rectangle noir ou blanc résiduel, et agrandissement de **25 %** des textes et commandes.
- [ ] Roue rose et rotation de **35°**, transition fluide de **180 ms**, sans fenêtre native secondaire inattendue.
- [ ] Les Options ne masquent ni le total, ni `CLICS`, ni Reset, ni la roue. La croix et la roue restent accessibles et ferment chacune le panneau.
- [ ] Dix ouvertures et fermetures des Options sans Reset, puis des clics physiques pendant le panneau ouvert et pendant sa transition : le total continue d’augmenter exactement, sans redémarrage.
- [ ] Compteur immobile pendant toute la transition sous X11/XWayland et Windows, y compris lors d’ouvertures et fermetures rapides.
- [ ] Glissement du bloc depuis `iWD` et depuis la barre `Options` lorsque le backend le permet, puis comportement près du bord supérieur et sur un second écran.
- [ ] Couleurs du Reset et confirmation intégrée. Annuler conserve le total, Confirmer le remet à zéro sans compter les clics sur les boutons.

### Comptage et persistance

- [ ] Clics gauche et droit, relâchements et doubles-clics selon les protocoles inclus.
- [ ] Sauvegarde périodique, absence de réécriture sans changement, sauvegarde finale et réouverture avec le même total.
- [ ] Fonctionnement réel du trousseau Linux ou Windows, sans repli en clair.
- [ ] Utilisation d’un dossier `--data-dir` jetable pour les essais. Ce paramètre isole les fichiers, pas les entrées du trousseau.

### Défaut toujours au-dessus, toujours à rejouer

- [ ] Reproduire le défaut signalé : avec `Toujours au-dessus` coché, cliquer dans une autre application et observer si elle passe devant le compteur.
- [ ] Décocher puis recocher l’option et consigner séparément l’état visuel et l’effet réel.
- [ ] Sous Linux, distinguer les essais X11/XWayland et Wayland natif. Sous Wayland natif, vérifier que l’interrupteur est inactif et tester séparément une éventuelle règle KWin `keepAbove`.
- [ ] Tester les modes fenêtré, borderless et plein écran lorsqu’ils sont disponibles.

## Limites conservées

- La fidélité pixel par pixel à la maquette, le rendu natif des arrondis, la fluidité ressentie, le comptage physique et l’ancrage réel ne sont pas validés par la compilation CI.
- Le mode **normal/compact** est volontairement exclu. Il fera l’objet d’une branche `feature/*` créée depuis `develop` après l’intégration validée de cette release dans `develop`.
- L’option `Toujours au-dessus` n’est pas persistée entre deux lancements.
- Graphismes définitifs et son ne sont pas chargés. Le widget affiche `GRAPHISME FUTUR` et `DisabledAudio` reste silencieux.
- Sous Linux, les clics injectés peuvent encore être comptés et le branchement à chaud des souris n’est pas géré.
- Les performances RAM, CPU, FPS, frame times et latence restent à mesurer.
- `main` et `develop` restent inchangés tant que cette release n’a pas été validée interactivement puis fusionnée selon le GitFlow convenu.
