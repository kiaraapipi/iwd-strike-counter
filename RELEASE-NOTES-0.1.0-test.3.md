# Notes de version 0.1.0-test.3

## Base et statut

- Candidate préparée depuis `develop` au commit de fusion `0a517aadcac057bf40f464ae26296e03c8e346b5`.
- Cette base intègre la [PR #11](https://github.com/kiaraapipi/iwd-strike-counter/pull/11), dont la tête de feature validée est `9a1e251ce63cb466082012449fa0b54006190ef7`.
- Branche GitFlow : `release/0.1.0-test.3`, créée après l’intégration de la fonctionnalité. Elle ne reprend ni l’ancienne tête invalide de la PR #8, ni les checks ou artefacts de `0.1.0-test.2`.
- La pull request de release vers `main` reste en **draft** pendant les tests. Ne pas la fusionner sans validation interactive explicite.
- `src/app.rs` est inchangé par rapport au `develop` intégré. Les modifications de cette branche sont limitées à la version, à l’aide, aux notes, à la documentation et au packaging.
- Les exécutables sont produits par GitHub Actions dans des artefacts avec leurs ZIP et empreintes SHA-256. Ils ne sont pas stockés dans le dépôt.
- Avant le packaging, chaque binaire doit répondre à `--help` avec la version `0.1.0-test.3` et la mention `300, 5 min`. Si ce contrôle échoue, le job échoue et aucun artefact n’est déposé.
- Le build Linux utilise `ubuntu-latest`, pas Bazzite. Sa compatibilité avec la machine Bazzite doit être observée. Le build Windows utilise `windows-latest`.
- Aucun mécanisme de signature des binaires n’est ajouté. Aucune clé, aucun trousseau et aucune sauvegarde réelle ne sont inclus.

## Nouveautés écrites dans le code

- Fenêtre principale de **168 × 96 points logiques**, avec coins arrondis et viewport native transparente.
- Emplacement `GRAPHISME FUTUR` réduit sous le compteur et total avec séparateurs de milliers français.
- Panneau d’options de **168 × 112 points**, attaché au-dessus dans la même viewport native. L’ensemble ouvert mesure **168 × 208 points**, sans fenêtre native secondaire.
- Déploiement et fermeture du panneau en **180 ms**, avec conservation de l’ancrage du compteur pendant les commandes natives.
- Roue dentée vectorielle rose lorsque le panneau est actif, avec rotation de **35°**.
- Déplacement du bloc en glissant `iWD` ou la barre `Options`, hors transition animée.
- Bouton Reset rouge `#C8283C`, survol `#E8374E`, bord `#FF7E92` et texte blanc. La confirmation et le Reset logique existants sont conservés.
- Sauvegarde par défaut inchangée à **300 secondes (5 minutes)**.

Ces éléments sont des constats de code. Ils ne sont pas encore des réussites interactives sur Linux ou Windows.

## Contenus des artefacts Actions

Les artefacts sont nommés :

- `iwd-strike-counter-0.1.0-test.3-linux-x86_64-files` ;
- `iwd-strike-counter-0.1.0-test.3-windows-x86_64-files`.

Chaque artefact Actions contient le ZIP versionné de la plateforme et son fichier `.zip.sha256`. L’artefact Actions est lui-même téléchargé dans une enveloppe ZIP qu’il faut extraire une première fois.

Le ZIP Linux contient le binaire `iwd-clicker-counter`, le README, la roadmap, ces notes, le protocole Linux, les scripts de gestion de l’accès aux souris et de mesure, la règle udev et un `SHA256SUMS.txt` interne.

Le ZIP Windows contient `iwd-clicker-counter.exe`, le README, la roadmap, ces notes, le protocole Windows et un `SHA256SUMS.txt` interne.

## Télécharger et vérifier

1. Ouvrir le run de la pull request de release, puis sa section **Artifacts**.
2. Télécharger uniquement les artefacts `0.1.0-test.3` correspondant à la plateforme à tester.
3. Extraire l’enveloppe Actions pour obtenir le ZIP versionné et son empreinte.
4. Vérifier le ZIP avant de l’extraire.

Sous Linux, dans le dossier contenant le ZIP et son empreinte :

```bash
sha256sum -c iwd-strike-counter-0.1.0-test.3-linux-x86_64.zip.sha256
```

Sous Windows, dans PowerShell :

```powershell
Get-Content .\iwd-strike-counter-0.1.0-test.3-windows-x86_64.zip.sha256
Get-FileHash -Algorithm SHA256 .\iwd-strike-counter-0.1.0-test.3-windows-x86_64.zip
```

Comparer les deux empreintes affichées. Après extraction du ZIP versionné, vérifier aussi son manifeste interne depuis sa racine :

```bash
sha256sum -c SHA256SUMS.txt
```

Sous Windows, comparer chaque fichier avec les empreintes de ce manifeste dans PowerShell.

## Essais interactifs demandés

### Interface et déplacement

- [ ] Relevé des dimensions fermées **168 × 96**, panneau **168 × 112** et vue ouverte **168 × 208**, avec la conversion en pixels physiques.
- [ ] Coins arrondis réellement transparents, sans rectangle noir ou blanc résiduel.
- [ ] Roue rose et rotation de **35°**, sans ouverture d’une fenêtre séparée.
- [ ] Panneau attaché au-dessus, même largeur, aucun écart, déploiement et fermeture fluides en **180 ms**.
- [ ] Compteur immobile pendant toute la transition, y compris lors d’ouvertures et fermetures rapides.
- [ ] Glissement du bloc depuis `iWD` et depuis la barre `Options`, puis comportement près du bord supérieur et sur un second écran.
- [ ] Couleurs du Reset et confirmation intégrée. Annuler conserve le total, Confirmer le remet à zéro sans compter les clics sur les boutons.

### Comptage et persistance

- [ ] Clics gauche et droit, relâchements et doubles-clics selon les protocoles inclus.
- [ ] Sauvegarde périodique, absence de réécriture sans changement, sauvegarde finale et réouverture avec le même total.
- [ ] Fonctionnement réel du trousseau Linux ou Windows, sans repli en clair.
- [ ] Utilisation d’un dossier `--data-dir` jetable pour les essais. Ce paramètre isole les fichiers, pas les entrées du trousseau.

### Défaut toujours au-dessus, toujours ouvert

- [ ] Reproduire le défaut signalé : avec `Toujours au-dessus` coché, cliquer dans une autre application et observer si elle passe devant le compteur.
- [ ] Décocher puis recocher l’option et consigner séparément l’état visuel et l’effet réel.
- [ ] Tester les modes fenêtré, borderless et plein écran lorsqu’ils sont disponibles.

**Le défaut « Toujours au-dessus » n’est pas corrigé dans cette candidate.** La commande `WindowLevel::AlwaysOnTop` est inchangée. Les autres fenêtres peuvent encore passer devant et rendre le compteur invisible.

## Limites conservées

- La fidélité pixel par pixel à la maquette, le rendu natif des arrondis, la fluidité ressentie et l’ancrage réel ne sont pas validés par la compilation CI.
- Aucun repli automatique du panneau sous la fenêtre principale n’est implémenté près du bord supérieur.
- L’option `Toujours au-dessus` n’est pas persistée entre deux lancements.
- Graphismes définitifs et son ne sont pas chargés. Le widget affiche `GRAPHISME FUTUR` et `DisabledAudio` reste silencieux.
- Sous Linux, les clics injectés peuvent encore être comptés et le branchement à chaud des souris n’est pas géré.
- Les performances RAM, CPU, FPS, frame times et latence restent à mesurer.
- `main` reste inchangé tant que cette release n’a pas été validée interactivement puis fusionnée selon le GitFlow convenu.
