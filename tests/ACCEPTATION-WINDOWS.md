# Acceptation Windows de iWD Strike Counter v0.3 et candidate V1

**Candidate `release/V1` :** [ACCEPTATION-V1-BADGES.md](ACCEPTATION-V1-BADGES.md) prévaut pour les badges, le mode admin, le comptage continu, le Reset, l’alarme du couvercle et ses arrêts, les dimensions étendues et le déplacement Normal. Les anciens cycles de dix visuels conservés plus bas décrivent uniquement la base historique v0.3.

**Statut :** protocole à exécuter plus tard sur une session Windows interactive. Aucune case n’est cochée dans l’environnement de rédaction.  
**Limite :** les tests unitaires et la compilation CI ne valident ni la souris physique, ni le hook réel, ni le GPU, ni le trousseau interactif, ni le rendu.

## A. Compilation et diagnostic graphique

- [ ] `cargo +stable fmt --all -- --check` réussit sur la tête testée.
- [ ] `cargo +stable clippy --all-targets --locked -- -D warnings` réussit sur la tête testée.
- [ ] `cargo +1.75.0 test --all-targets --locked` réussit sur la tête testée.
- [ ] `cargo +1.75.0 build --release --locked` réussit sur la tête testée.
- [ ] `python3 scripts/check_render_shaders.py` valide les quatre shaders en GLSL 3.30 avec `glslangValidator`, ou le rapport Linux de la même tête est rejoint par une validation GPU Windows.
- [ ] Le journal de démarrage indique OpenGL, GLSL, le vendeur et le renderer.
- [ ] Le GPU réel, son pilote, Windows, la résolution et le facteur DPI sont consignés.
- [ ] Le contexte expose au minimum **OpenGL desktop 3.3 et GLSL 3.30**.
- [ ] Un contexte insuffisant produit une erreur explicite et ne démarre ni la capture ni la sauvegarde.
- [ ] Une compilation Windows réussie n’est pas utilisée comme preuve de compatibilité avec toutes les cartes graphiques.

## B. Capture physique

- [ ] Un appui gauche ajoute exactement 1.
- [ ] Un appui droit ajoute exactement 1 au même total.
- [ ] Un double-clic gauche ajoute exactement 2, jamais 1 ni 3.
- [ ] Un double-clic droit ajoute exactement 2, jamais 1 ni 3.
- [ ] Les relâchements, mouvements, la molette et le bouton central n’ajoutent rien.
- [ ] La séquence réellement observée par le hook confirme deux notifications `DOWN` comptées, sans ajout d’un message `DBLCLK`.
- [ ] Les clics pendant les Options, leurs transitions et les changements Compact/Normal sont enregistrés.
- [ ] Après dix ouvertures/fermetures et dix changements de mode, sans Reset, les clics suivants augmentent encore exactement le total.
- [ ] Les clics sur `open here`, le couvercle, Reset, la croix, la roue, les touches du clavier, BACKSPACE et CONFIRMER sont comptés.
- [ ] La capture reste active pendant les Options admin et la confirmation. Chaque appui physique ajoute exactement **1**, sans incrémentation manuelle supplémentaire par l’IHM.
- [ ] Annuler ou fermer les Paramètres conserve le total et laisse la capture active. Après un Reset réussi, le comptage continue sur le nouveau total.
- [ ] Fermer l’application arrête le comptage et le thread de capture.

## C. Clics injectés

L’outil d’injection, le compte de test et le protocole seront approuvés séparément avant toute installation ou exécution.

- [ ] Un clic physique de référence ajoute exactement 1 avant le test d’injection.
- [ ] Un clic gauche injecté n’ajoute rien.
- [ ] Un clic droit injecté n’ajoute rien.
- [ ] Un double-clic injecté n’ajoute rien.
- [ ] Une injection depuis un processus de niveau d’intégrité inférieur n’ajoute rien, si ce cas peut être testé sans affaiblir la sécurité du compte.
- [ ] Un clic physique après les injections ajoute de nouveau exactement 1.
- [ ] Tout clic injecté encore compté est consigné comme un échec, sans contourner le filtre.

## D. Interface, dimensions et fidélité visuelle

- [ ] Le titre visible est **iWD Strike Counter** et la signature est **iWD!**.
- [ ] Normal fermé : zone utile **360 × 202 px**, viewport native **488 × 330 px** à l’échelle 1.
- [ ] Compact fermé : zone utile **250 × 80 px**, viewport native **378 × 208 px** à l’échelle 1.
- [ ] Paramètres : zone utile **360 × 614 px**, dans la même viewport native et au-dessus du compteur.
- [ ] Une marge transparente de **64 px par côté** entoure les zones utiles. Normal ouvert : zone utile **360 × 816 px**, viewport **488 × 944 px**. Compact ouvert : zone utile **360 × 694 px**, viewport **488 × 822 px**.
- [ ] Pendant la confirmation, les Paramètres atteignent **360 × 752 px**, avec viewports **488 × 1082 px** en Normal et **488 × 960 px** en Compact.
- [ ] En Compact ouvert, le compteur reste ancré et le panneau déborde de **55 px** de chaque côté dans la zone utile, hors marges transparentes.
- [ ] Les ombres externes ne sont pas clippées par la viewport et les marges restent transparentes, sans rectangle noir ou blanc résiduel.
- [ ] La conversion avec la mise à l’échelle Windows réelle est consignée.
- [ ] Seule la roue ouvre les paramètres. Le sélecteur Compact/Normal fonctionne et aucun bouton `OPTIONS` additionnel n’apparaît.
- [ ] En Compact, total et roue de **38 px** sont alignés horizontalement et centrés verticalement, sans `CLICS` ni graphisme.
- [ ] En Normal avec badge, le total est à droite du badge et centré verticalement sur la fenêtre, avec `CLICS` juste en dessous ; sa police s’adapte aux totaux courts et longs, et le nom réduit reste tout en bas à droite sans débordement.
- [ ] Seuls les quatre fichiers **Lato 400/700/800/900** sont embarqués. Les replis **650→700, 750→800, 850→900, 950→900** et les chiffres tabulaires sont contrôlés visuellement.
- [ ] Les espacements, dégradés, bordures, coins arrondis et ombres sont comparés à la maquette.
- [ ] La roue et l’icône Power sont bien les créations vectorielles originales du projet, sans reprise des contours ou assets **nucleo-sharp**. La coche reste vectorielle car **✓ U+2713 est absent de Lato**.
- [ ] Pour V1, les **19 badges**, leurs halos et leurs noms sont comparés selon `ACCEPTATION-V1-BADGES.md`. Le flou, l’épaisseur du couvercle et la composition alpha sont aussi comparés visuellement.
- [ ] Le formulaire de confirmation conserve une largeur maximale de **300 px** et sa hauteur est comparée au CSS auto de la maquette.
- [ ] Les coins arrondis et les marges de 64 px sont transparents, sans rectangle noir ou blanc résiduel.
- [ ] Tout écart connu est corrigé ou explicitement arbitré avant de cocher la fidélité.

## E. Graphismes historiques, animations et Reset V1

**L’ancien cycle de dix visuels ci-dessous est historique et ne s’applique pas à `release/V1`.** Utiliser les 19 badges du protocole V1.

- [ ] Les dix visuels apparaissent en Normal dans l’ordre validé, toutes les **2 000 clics**, avec retour à Béret à **20 000 clics**.
- [ ] Aucun visuel n’apparaît en Compact.
- [ ] Les paliers logiques **1 000/10 000** sont conservés et l’absence de son avec `DisabledAudio` est consignée.
- [ ] Le panneau et le mode animés en **180 ms**, l’interrupteur en **160 ms**, le graphisme en **360 ms** et le couvercle en **700 ms** sont observés.
- [ ] Ces animations jouent également lorsque le réglage Windows de réduction des animations est activé, puis le réglage initial est restauré.
- [ ] Le couvercle fermé bloque Reset. Les deux charnières et le bouton **open here** de **104 × 32 px** sont visibles. Pendant la confirmation, `open here` reste entièrement visible au-dessus du tiroir qui commence à **y = 512 px**.
- [ ] La rotation de **0 à 105°**, la perspective **900**, l’épaisseur, la courbe et le flou de **3 px** sont comparés à la maquette.
- [ ] Le couvercle et la confirmation restent dans le panneau opaque. Le flou est comparé à la maquette en vérifiant que le callback copie le framebuffer de l’application après le contenu sous-jacent et avant le verre ou le formulaire. Toute nécessité de capturer le bureau doit être démontrée par un écart, sans ajout aveugle de capture desktop.
- [ ] L’ouverture illumine Reset et déclenche le gyrophare de **1,15 s**.
- [ ] Reset ouvre la confirmation dans la même fenêtre, avec le flou candidat de **7 px**.
- [ ] Une valeur vide ou incorrecte ne change rien. Seule la valeur courante exacte permet le Reset.
- [ ] Annuler conserve le total sans interrompre la capture. La croix et la roue ferment les Paramètres pendant la confirmation, hors écriture effective en cours.
- [ ] Confirmer remet le total à zéro, revient au premier badge et ferme les Options.
- [ ] `Alarme-3x-atelier.wav` joue une seule fois à l’ouverture, sans boucle, et s’arrête lors de toute fermeture effective du couvercle ou du flux Reset, notamment par `open here`, par les Options ou après un Reset réussi.
- [ ] Ouvrir la confirmation ou échouer le Reset ne demande pas l’arrêt de l’alarme ; les trois sons de badges restent indépendants de ce comportement.
- [ ] Après Reset, la capture reste active et la nouvelle époque empêche le rechargement de l’ancienne sauvegarde.

## F. Cycle de vie et persistance

- [ ] Le trousseau Windows fonctionne interactivement, sans repli en clair.
- [ ] L’aide indique `--save-interval-secs` avec un défaut de 300 secondes.
- [ ] Après des clics, une sauvegarde périodique est observée sans fermer l’application.
- [ ] Sans changement pendant plus de 5 minutes, aucune réécriture périodique n’est observée.
- [ ] Fermer immédiatement après des clics déclenche la sauvegarde finale.
- [ ] Fermer sans changement depuis la dernière sauvegarde ne réécrit pas le fichier.
- [ ] La sauvegarde chiffrée et sa copie de récupération conservent le total.
- [ ] Le Reset crée une nouvelle époque et une nouvelle clé, puis supprime l’ancienne clé.
- [ ] L’emplacement technique et le format de sauvegarde restent compatibles avec les versions précédentes.

## G. Déplacement, position et toujours-au-dessus

- [ ] La position initiale conserve **16 px à l’échelle 1 entre le compteur visible et les bords droit et inférieur**. La viewport native et ses marges transparentes peuvent dépasser de l’écran.
- [ ] Les marges transparentes ne masquent pas le bureau et leur comportement de clic est consigné : aucune zone invisible ne doit intercepter les clics sans arbitrage explicite.
- [ ] Glisser dans la bande haute Normal déplace la fenêtre fermée, puis le bloc complet lorsque les paramètres sont ouverts. Toute la largeur disponible est prenable, sauf la roue et sa petite marge.
- [ ] Une ligne discrète sépare cette bande de la zone basse, qui ne lance aucun glissement.
- [ ] Le glissement depuis la barre Paramètres est testé.
- [ ] Le panneau reste attaché au-dessus, sans écart et sans déplacer le compteur pendant les transitions.
- [ ] Plusieurs ouvertures, fermetures et changements de mode rapides ne provoquent ni dérive, ni scintillement, ni blocage.
- [ ] Près du bord supérieur et sur un second écran, la position réelle, les marges hors écran et le clipping sont consignés.
- [ ] **Toujours-au-dessus est désactivé au lancement** : l’interrupteur et l’effet natif initial sont consignés séparément.
- [ ] **La première activation suffit**, sans cycle préalable de l’option ; l’état visuel et l’effet réel sont consignés séparément.
- [ ] Après décochage puis recochage, l’état visuel et l’effet réel sont consignés séparément.
- [ ] Le comportement avec une autre application et avec un jeu fenêtré, borderless et plein écran exclusif est consigné séparément sans garantie préalable, notamment pour BG3.
- [ ] Le focus initial et la performance du hook sont consignés.

## H. Ressources Windows

- [ ] Une session au repos sans animation est mesurée pendant au moins 5 minutes.
- [ ] Une session de comptage physique est mesurée pendant au moins 5 minutes.
- [ ] Un scénario séparé mesure Options, changements de mode, couvercle 3D et confirmation.
- [ ] Les compteurs Windows utilisés sont nommés précisément dans le rapport. Ne pas assimiler silencieusement `Working Set`, `Private Working Set` ou mémoire privée au RSS Linux.
- [ ] Mémoire maximale, CPU moyen, pics, durée et nombre d’échantillons sont consignés.
- [ ] Les cibles **RSS ≤ 40 Mo** et **CPU ≤ 0,5 %** sont évaluées avec une métrique explicitement arbitrée pour Windows.
- [ ] La mesure est recommencée après redémarrage et après un Reset.

| Session | Durée | Mémoire maximale et compteur utilisé | CPU moyen | GPU/pilote/DPI | Observations |
|---|---:|---:|---:|---|---|
| Repos |  |  |  |  |  |
| Comptage |  |  |  |  |  |
| Animations |  |  |  |  |  |

```powershell
powershell -File scripts/measure-process.ps1 .\iwd-clicker-counter.exe
```

Le script mesure `WorkingSet64` et les temps utilisateur/noyau de tout le processus, threads compris. Dans le CSV, `working_set_kib` ne doit pas être renommé en RSS. Le CPU brut utilise une base où **100 % correspond à un cœur**, sans normalisation par le nombre de cœurs. Il ne mesure ni mémoire privée exclusive, ni PSS, ni FPS, ni frame times, ni latence en jeu.

**Tant que ce protocole n’est pas exécuté, le backend Windows reste compilé et testé automatiquement, mais pas validé interactivement.**
