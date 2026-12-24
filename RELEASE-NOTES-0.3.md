# Notes de version 0.3

## Base et statut

- Candidate de **second test 0.3**, et non publication finale. La règle de version reste **0.1, 0.2, 0.3, etc.** La version **1.0** ne sera préparée que sur demande explicite après de nombreux essais.
- `release/0.3` part du `develop` intégrant la [PR #19](https://github.com/kiaraapipi/iwd-strike-counter/pull/19), après les cinq checks verts sur sa tête exacte.
- `Cargo.toml` et le `Cargo.lock` de l’application portent **0.3.0**. `PACKAGE_VERSION` porte **0.3**, utilisé pour les notes et les noms des ZIP.
- La PR de `release/0.3` vers `main` doit rester en **draft** pendant ce second test. Aucune fusion vers `main`, aucun tag et aucune publication finale ne sont autorisés sans le feu vert explicite de l’utilisateur.
- La compilation est effectuée par GitHub Actions, pas sur le PC Bazzite. Les checks automatisés ne valident ni le GPU physique, ni les pixels, ni la capture réelle, ni le positionnement, ni le toujours-au-dessus, ni les ressources.

## Corrections écrites dans le code

Ces éléments décrivent l’implémentation à tester. **Ils ne sont pas déclarés corrigés sur machine avant le retour du second test.**

- **Capture Linux :** les nœuds `/dev/input/event*` sont énumérés explicitement. Un nœud déclarant `BTN_LEFT` ou `BTN_RIGHT` est capturé même si les axes de déplacement sont exposés sur un autre nœud. Les captures actives et les erreurs d’ouverture sont journalisées dans le terminal au lieu d’être masquées.
- **Roue dentée :** la zone reste **38 px**. Le nouveau dessin utilise **huit dents courtes et une couronne épaisse**, sans rayons ni double moyeu, pour ne plus évoquer un gouvernail de bateau.
- **Toujours-au-dessus :** l’option est **désactivée au lancement** et la viewport initiale demande le niveau natif `Normal`. La première activation dans les paramètres demande `AlwaysOnTop`, sans cycle préalable désactivation/réactivation.
- L’IHM Rust/OpenGL Compact/Normal, les marges transparentes, le Reset protégé, les dix graphismes abstraits, la sauvegarde chiffrée et les paliers logiques sont conservés. Leur fidèle rendu et leur comportement réel restent soumis aux protocoles d’acceptation.

## Artefacts Actions attendus

- `iwd-strike-counter-0.3-linux-x86_64-files` ;
- `iwd-strike-counter-0.3-windows-x86_64-files`.

Chaque artefact doit contenir le ZIP de sa plateforme et son fichier `.zip.sha256`. L’artefact Actions est lui-même téléchargé dans une enveloppe ZIP qu’il faut extraire une première fois. Sa présence et son contenu doivent être contrôlés dans la section **Artifacts** du run : un job d’upload vert ne remplace pas ce contrôle.

Le ZIP Linux contient le binaire `iwd-clicker-counter`, le README, la roadmap, ces notes, le protocole Linux, les scripts de gestion de l’accès aux souris et de mesure, la règle udev, les licences et un `SHA256SUMS.txt` interne. Le ZIP Windows contient `iwd-clicker-counter.exe`, la documentation, le protocole Windows, les licences et son manifeste interne.

## Télécharger, vérifier et lancer sous Bazzite

1. Ouvrir le run de la PR `release/0.3`, puis sa section **Artifacts**.
2. Télécharger `iwd-strike-counter-0.3-linux-x86_64-files` et extraire cette enveloppe Actions.
3. Dans le dossier contenant le ZIP interne et son empreinte, exécuter :

```bash
sha256sum -c iwd-strike-counter-0.3-linux-x86_64.zip.sha256
unzip iwd-strike-counter-0.3-linux-x86_64.zip
cd iwd-strike-counter-0.3-linux-x86_64
sha256sum -c SHA256SUMS.txt
```

4. Lancer **depuis un terminal et sans `--no-capture`**, afin de tester les clics physiques et de conserver les journaux :

```bash
chmod +x iwd-clicker-counter
./iwd-clicker-counter --window-backend x11
```

Ne pas lancer l’application en root. Si le terminal indique précisément une ouverture evdev refusée, utiliser ensuite le script fourni `bash scripts/install-input-access.sh`, reconnecter la souris et rouvrir la session Plasma avant de refaire l’essai. Conserver le message exact dans tous les cas.

## Second test demandé

- [ ] Lancer sans `--no-capture` et relever les lignes `capture passive active sur …` ou le message d’erreur exact.
- [ ] Vérifier qu’un appui gauche ajoute exactement 1, qu’un appui droit ajoute exactement 1 au même total et qu’un double-clic ajoute exactement 2.
- [ ] Vérifier que les relâchements, les mouvements, la molette, le bouton central et le clavier n’ajoutent rien.
- [ ] Comparer la roue à une roue dentée mécanique, et non à un gouvernail, puis vérifier qu’elle ouvre toujours les paramètres.
- [ ] Constater que **Toujours au-dessus est désactivé au lancement**, tant dans l’interrupteur que dans le comportement observable.
- [ ] Activer **une seule fois** Toujours au-dessus, sans le désactiver puis le réactiver, et tester avec une autre fenêtre. Consigner séparément l’état de l’interrupteur et l’effet natif réel.
- [ ] Distinguer les résultats **X11/XWayland** et **Wayland natif**. Sous Wayland natif, tester séparément une éventuelle règle KWin `keepAbove`.
- [ ] Vérifier l’absence de régression sur Compact/Normal, les Options, la transparence, le positionnement, le Reset et la persistance.
- [ ] Consigner les mesures RSS/CPU avec `bash scripts/measure-process.sh ./iwd-clicker-counter`. Les cibles **RSS ≤ 40 Mo** et **CPU ≤ 0,5 %** ne sont pas présumées atteintes.
- [ ] Exécuter séparément le protocole Windows avant de déclarer cette plateforme validée.

Les protocoles complets sont inclus dans `tests/ACCEPTATION-LINUX.md` et `tests/ACCEPTATION-WINDOWS.md`. Aucune case n’est cochée à l’avance.

## Limites conservées

- Le build Linux de release utilise `ubuntu-latest`, pas Bazzite. Sa compatibilité avec la machine cible doit être observée.
- Sous Linux, les clics injectés peuvent encore être comptés et les souris ne sont pas réénumerées à chaud.
- Sous Wayland natif, le positionnement, le glissement et le toujours-au-dessus dépendent des capacités du compositeur.
- La fidélité pixel par pixel n’est pas déclarée. Les approximations visuelles restent documentées dans `docs/v0.3-rendering-spike.md`.
- `DisabledAudio` ne joue aucun son. Les mesures ne couvrent ni FPS, ni frame times, ni latence en jeu.
- `--data-dir` isole les fichiers de sauvegarde, pas les entrées du trousseau système.
- `main` reste inchangé tant que le second test n’a pas reçu le feu vert explicite de l’utilisateur.
