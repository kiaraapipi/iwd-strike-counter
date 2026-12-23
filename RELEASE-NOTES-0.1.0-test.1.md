# iWD Strike Counter 0.1.0-test.1

## Base et statut

- Candidate préparée depuis `develop` au commit `67fbe1ca108c038754636d67cf3921e3e3ca456b`.
- Branche GitFlow : `release/0.1.0-test.1`.
- La pull request de release vers `main` reste en **draft** pendant les tests. Ne pas la fusionner avant validation interactive. Après validation, la fusion dans `main` et le report dans `develop` suivront le GitFlow convenu.
- Les exécutables sont produits par GitHub Actions, puis placés dans des artefacts avec leurs ZIP et empreintes SHA-256. Ils ne sont pas stockés dans le dépôt.
- Avant le packaging, chaque binaire doit répondre à `--help` avec la version `0.1.0-test.1` et la mention `300, 5 min`. Si ce contrôle de fumée échoue, le job échoue et aucun artefact n’est déposé.
- Le build Linux utilise `ubuntu-latest`, pas Bazzite. Sa compatibilité avec la machine Bazzite doit être observée.
- Le build Windows utilise `windows-latest`. Compilation et tests automatiques ne valent pas validation de la souris, du hook, du trousseau ou de la fermeture réels.
- Aucun mécanisme de signature des binaires n’est ajouté par ce workflow.
- Aucune clé, aucun trousseau et aucune sauvegarde réelle ne sont inclus.

## Ce que contiennent les artefacts Actions

Les artefacts sont nommés :

- `iwd-strike-counter-0.1.0-test.1-linux-x86_64-files` ;
- `iwd-strike-counter-0.1.0-test.1-windows-x86_64-files`.

Chaque artefact Actions contient deux fichiers :

1. le ZIP versionné de la plateforme ;
2. son fichier `.zip.sha256`.

L’artefact Actions est lui-même téléchargé sous forme d’enveloppe ZIP. Il faut donc extraire cette enveloppe une première fois pour obtenir le ZIP versionné et son empreinte.

Le ZIP Linux contient le binaire `iwd-clicker-counter`, le README, ces notes, le protocole Linux, les scripts de gestion de l’accès aux souris et de mesure, la règle udev et un `SHA256SUMS.txt` interne.

Le ZIP Windows contient `iwd-clicker-counter.exe`, le README, ces notes, le protocole Windows et un `SHA256SUMS.txt` interne.

## Télécharger et vérifier

1. Ouvrir le job Linux ou Windows de la pull request de release, puis revenir au résumé du run pour accéder à la section **Artifacts**.
2. Télécharger l’artefact `...-files` correspondant à la plateforme.
3. Extraire l’enveloppe Actions pour retrouver le ZIP versionné et le fichier `.zip.sha256`.
4. Vérifier le ZIP avant de l’extraire.

Sous Linux, dans le dossier contenant ces deux fichiers :

```bash
sha256sum -c iwd-strike-counter-0.1.0-test.1-linux-x86_64.zip.sha256
```

Sous Windows, dans PowerShell, dans le dossier contenant ces deux fichiers :

```powershell
Get-Content .\iwd-strike-counter-0.1.0-test.1-windows-x86_64.zip.sha256
Get-FileHash -Algorithm SHA256 .\iwd-strike-counter-0.1.0-test.1-windows-x86_64.zip
```

Comparer les deux empreintes affichées. Elles doivent être identiques.

Après extraction du ZIP versionné, le `SHA256SUMS.txt` interne permet aussi de vérifier les fichiers livrés. Sous Linux, depuis le dossier racine du paquet :

```bash
sha256sum -c SHA256SUMS.txt
```

## Le trousseau dans ce prototype

Le trousseau est le magasin de secrets du système utilisé par la crate `keyring`. L’application y enregistre une clé aléatoire de 32 octets, encodée en 64 caractères hexadécimaux, dans le service `fr.iwd.clicker-counter`. Le nom de l’entrée dépend de l’époque, par exemple `epoch-00000000000000000000000000000001`.

Le fichier `counter.v1` contient le total chiffré. La clé nécessaire pour le déchiffrer est conservée séparément dans le trousseau. Sans la clé correspondante, la sauvegarde ne peut pas être relue.

- Au premier lancement ou après un Reset, une nouvelle époque et une nouvelle clé sont créées.
- Le Reset supprime l’ancienne clé après la création de la nouvelle époque.
- Si le trousseau est indisponible, l’application doit afficher une erreur et ne doit pas créer de repli en clair.
- `--data-dir` isole les fichiers de sauvegarde, **pas les entrées du trousseau**. Utiliser de préférence un compte de test pour éviter toute confusion avec de vraies données.

## Validation interactive requise

### Sauvegarde

- Vérifier que l’aide affiche le défaut de 300 secondes, soit 5 minutes.
- Après des clics, observer une sauvegarde périodique sans fermer l’application.
- Pendant plus de 5 minutes sans clic ni échec de sauvegarde, vérifier qu’il n’y a pas de réécriture.
- Fermer immédiatement après des clics et vérifier la tentative de sauvegarde finale.
- Fermer sans changement depuis la dernière sauvegarde et vérifier l’absence de réécriture.
- Fermer puis rouvrir pour vérifier la récupération du total et le fonctionnement du trousseau.

Un crash ou un arrêt forcé ne garantit pas la sauvegarde finale. La fenêtre de perte peut atteindre environ 5 minutes par défaut, plus l’écriture en cours.

### Capture et plateforme

- Suivre les protocoles `tests/ACCEPTATION-LINUX.md` et `tests/ACCEPTATION-WINDOWS.md` inclus dans les ZIP.
- Vérifier les clics gauche et droit, les relâchements et les doubles-clics à exactement +2, jamais +3.
- Sous Windows, tester le rejet des clics injectés puis le retour des clics physiques, avec un outil et un compte approuvés séparément.
- Sous Linux, conserver la limite documentée : les clics injectés peuvent encore être comptés, aucun filtrage fiable n’est déclaré.
- Sous Linux, suivre le README pour la règle udev, la reconnexion de la souris et la réouverture de session. Ne pas exécuter ces opérations sur un compte ou une machine de production sans préparation.
- Consigner toute erreur complète, ainsi que les mesures RAM, CPU, FPS, frame times et latence lorsque le protocole le demande.

## Limites conservées

- Graphismes définitifs non chargés : le widget affiche `iWD PROVISOIRE`.
- Aucun son joué : `DisabledAudio` reste un point d’extension.
- Pas de branchement à chaud des souris sous Linux dans ce prototype.
- Position, focus, multi-écrans, plein écran et intégration KWin/Wayland restent à valider.
- Les paliers sonores et visuels restent à 1 000/10 000 dans cette candidate. Le passage des visuels à 2 000 clics appartient à une évolution ultérieure.
- `main` reste inchangé tant que la release n’a pas été validée puis fusionnée selon le GitFlow convenu.
