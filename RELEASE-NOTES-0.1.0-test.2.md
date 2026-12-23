# iWD Strike Counter 0.1.0-test.2

## Base et statut

- Candidate préparée après les essais explicitement cochés de `0.1.0-test.1` et l’intégration de la fonctionnalité IHM dans `develop` par la [PR #9](https://github.com/kiaraapipi/iwd-strike-counter/pull/9).
- Base exacte : commit `ffdf79397db5710fc8021ae08ca9958a8fd4f155` sur `develop`, commit de fusion de la PR #9.
- La tête feature `2e10c3a96ac16f5ccf835d0f2456c7b0afa2205c` a obtenu trois succès sur le [run `51270449671`](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51270449671). Les checks propres à cette release doivent être lus séparément sur sa tête.
- Branche GitFlow : `release/0.1.0-test.2`, créée après suppression vérifiée de l’ancienne branche invalide.
- La pull request de release reste en **draft** pendant les tests. Ne pas la fusionner avant une nouvelle validation interactive explicite.
- `0.1.0-test.1` a été validée par l’utilisateur sur les essais explicitement cochés, puis fusionnée dans `main` par la [PR #6](https://github.com/kiaraapipi/iwd-strike-counter/pull/6). Les essais non réalisés ne sont pas des succès.
- Après succès des jobs de cette release, les exécutables sont produits par GitHub Actions et placés dans des artefacts avec leurs ZIP et empreintes SHA-256. Ils ne sont pas stockés dans le dépôt.
- Avant le packaging, chaque binaire doit répondre à `--help` avec la version `0.1.0-test.2` et la mention `300, 5 min`.
- Le build Linux utilise `ubuntu-latest`, pas Bazzite. Le build Windows utilise `windows-latest`. Compilation et tests automatiques ne valent pas validation interactive.
- Aucun mécanisme de signature des binaires n’est ajouté par ce workflow.
- Aucune clé, aucun trousseau et aucune sauvegarde réelle ne sont inclus.

## Nouveautés demandées après les premiers essais

- Fenêtre principale réduite de **252 × 144** à **168 × 72 points logiques** : largeur réduite d’environ 33 % et hauteur divisée par deux.
- Visuel provisoire réduit et placé **sous le compteur**.
- Déplacement de la fenêtre en glissant la zone **iWD** de la barre supérieure.
- Nouveau bouton **⚙** ouvrant une fenêtre d’options.
- Options placées au-dessus de la fenêtre principale et alignées sur son bord droit lorsque l’espace le permet. Si la place manque au-dessus, le panneau est placé en dessous.
- Fenêtre native secondaire lorsque la plateforme le permet, avec un repli compact intégré à la fenêtre principale sinon.
- Option **Toujours au-dessus** pour la fenêtre principale et le panneau d’options. La case est cochée au lancement pour conserver l’intention de `0.1.0-test.1`, et peut être décochée.
- Confirmation de Reset compactée pour tenir dans la nouvelle hauteur.

L’option « Toujours au-dessus » est limitée à la **session en cours**. Elle envoie une demande au gestionnaire de fenêtres, sans garantir le résultat sous Wayland, X11, Windows ou face à un jeu plein écran. Une case cochée ne prouve donc pas que le système applique le niveau demandé. Le déplacement, l’attachement du panneau et le niveau de fenêtre doivent être observés sur chaque machine.

Le compteur, la capture, les formats de données, les clés du trousseau, la politique de Reset et la sauvegarde groupée à **300 secondes** sont inchangés.

## Ce que contiennent les artefacts Actions

Les artefacts attendus sont :

- `iwd-strike-counter-0.1.0-test.2-linux-x86_64-files` ;
- `iwd-strike-counter-0.1.0-test.2-windows-x86_64-files`.

Chaque artefact Actions contient deux fichiers :

1. le ZIP versionné de la plateforme ;
2. son fichier `.zip.sha256`.

L’artefact Actions est lui-même téléchargé sous forme d’enveloppe ZIP. Il faut extraire cette enveloppe une première fois pour obtenir le ZIP versionné et son empreinte.

Les paquets contiennent le binaire, le README, ces notes, la roadmap V1, le protocole de la plateforme et un `SHA256SUMS.txt` interne. Le ZIP Linux contient aussi les scripts de gestion de l’accès aux souris et de mesure, ainsi que la règle udev.

## Télécharger et vérifier

1. Ouvrir le job Linux ou Windows de la pull request de release, puis revenir au résumé du run pour accéder à **Artifacts**.
2. Télécharger l’artefact `...-files` correspondant à la plateforme.
3. Extraire l’enveloppe Actions pour retrouver le ZIP versionné et le fichier `.zip.sha256`.
4. Vérifier le ZIP avant de l’extraire.

Sous Linux, dans le dossier contenant ces deux fichiers :

```bash
sha256sum -c iwd-strike-counter-0.1.0-test.2-linux-x86_64.zip.sha256
```

Sous Windows, dans PowerShell :

```powershell
Get-Content .\iwd-strike-counter-0.1.0-test.2-windows-x86_64.zip.sha256
Get-FileHash -Algorithm SHA256 .\iwd-strike-counter-0.1.0-test.2-windows-x86_64.zip
```

Comparer les deux empreintes affichées. Après extraction, le `SHA256SUMS.txt` interne permet aussi de vérifier les fichiers livrés.

## Le trousseau dans ce prototype

Le trousseau est le magasin de secrets du système utilisé par la crate `keyring`. L’application y enregistre une clé aléatoire de 32 octets, encodée en 64 caractères hexadécimaux, dans le service `fr.iwd.clicker-counter`. Le nom de l’entrée dépend de l’époque.

Le fichier `counter.v1` contient le total chiffré. La clé nécessaire pour le déchiffrer est conservée séparément dans le trousseau.

- Au premier lancement ou après un Reset, une nouvelle époque et une nouvelle clé sont créées.
- Le Reset supprime l’ancienne clé après la création de la nouvelle époque.
- Si le trousseau est indisponible, l’application doit afficher une erreur et ne doit pas créer de repli en clair.
- `--data-dir` isole les fichiers de sauvegarde, **pas les entrées du trousseau**. Utiliser de préférence un compte de test.

## Validation interactive de cette candidate

### Interface et fenêtre

- Vérifier que la hauteur principale ne dépasse pas 72 points logiques et que la largeur cible est 168 points logiques, en consignant aussi la conversion physique avec la mise à l’échelle.
- Vérifier que le total, `CLICS`, `iWD`, Reset et la roue dentée restent visibles et utilisables.
- Vérifier que le visuel réduit est sous le compteur et que les messages d’erreur restent lisibles ou accessibles par survol.
- Glisser la zone `iWD` pour déplacer la fenêtre, puis répéter l’opération plusieurs fois.
- Ouvrir les options avec la roue dentée et vérifier leur position après plusieurs déplacements de la fenêtre principale.
- Approcher la fenêtre du bord supérieur pour vérifier le repli du panneau d’options sous la fenêtre principale.
- Décocher puis recocher **Toujours au-dessus**, cliquer dans une autre application à chaque étape et consigner l’effet réel séparément de l’état de la case.
- Répéter ce contrôle avec un jeu fenêtré, borderless et plein écran lorsque ces modes sont disponibles. Ne pas déclarer le comportement valide sans observation.
- Fermer les options avec leur bouton et avec la roue dentée, puis vérifier que le compteur et la capture continuent de fonctionner.

### Fonctions conservées

- Suivre les protocoles `tests/ACCEPTATION-LINUX.md` et `tests/ACCEPTATION-WINDOWS.md` inclus dans les ZIP.
- Vérifier les clics gauche et droit, les relâchements et les doubles-clics à exactement +2, jamais +3.
- Vérifier la sauvegarde périodique, l’absence de réécriture sans changement, la fermeture normale et la réouverture.
- Sous Windows, tester le rejet des clics injectés puis le retour des clics physiques, avec un outil et un compte approuvés séparément.
- Sous Linux, conserver la limite documentée : les clics injectés peuvent encore être comptés.
- Consigner toute erreur complète, ainsi que les mesures RAM, CPU, FPS, frame times et latence lorsque le protocole le demande.

Un crash ou un arrêt forcé ne garantit pas la sauvegarde finale. La fenêtre de perte peut atteindre environ 5 minutes par défaut, plus l’écriture en cours.

## Limites conservées

- Graphismes définitifs non chargés : le widget affiche `iWD PROVISOIRE`.
- Aucun son joué : `DisabledAudio` reste un point d’extension.
- Pas de branchement à chaud des souris sous Linux dans ce prototype.
- Position, focus, multi-écrans, plein écran et intégration KWin/Wayland restent à valider.
- Les paliers sonores et visuels restent à 1 000/10 000 dans cette candidate. Le passage des visuels à 2 000 clics appartient à une évolution ultérieure.
- La roadmap détaillée et les cases restant à valider sont dans `ROADMAP-V1.md`.
