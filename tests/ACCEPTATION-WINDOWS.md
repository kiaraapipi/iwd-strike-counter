# Acceptation Windows du prototype iWD Clicker Counter

**Statut :** protocole à exécuter sur une session Windows interactive. Aucune case n’est cochée dans l’environnement de rédaction.  
**Limite :** les tests unitaires et la compilation CI ne valident ni la souris physique, ni le hook réel, ni le trousseau interactif.

## A. Capture physique

- [ ] Un appui gauche ajoute exactement 1.
- [ ] Un appui droit ajoute exactement 1 au même total.
- [ ] Un double-clic gauche ajoute exactement 2, jamais 1 ni 3.
- [ ] Un double-clic droit ajoute exactement 2, jamais 1 ni 3.
- [ ] Les relâchements, mouvements, la molette et le bouton central n’ajoutent rien.
- [ ] La séquence réellement observée par le hook confirme deux notifications `DOWN` comptées, sans ajout d’un message `DBLCLK`.

## B. Clics injectés

L’outil d’injection, le compte de test et le protocole seront approuvés séparément avant toute installation ou exécution.

- [ ] Un clic physique de référence ajoute exactement 1 avant le test d’injection.
- [ ] Un clic gauche injecté n’ajoute rien.
- [ ] Un clic droit injecté n’ajoute rien.
- [ ] Un double-clic injecté n’ajoute rien.
- [ ] Une injection depuis un processus de niveau d’intégrité inférieur n’ajoute rien, si ce cas peut être testé sans affaiblir la sécurité du compte.
- [ ] Un clic physique après les injections ajoute de nouveau exactement 1.
- [ ] Tout clic injecté encore compté est consigné comme un échec, sans contourner le filtre.

## C. Cycle de vie et persistance

- [ ] Le trousseau Windows fonctionne interactivement, sans repli en clair.
- [ ] L’aide indique `--save-interval-secs` avec un défaut de 300 secondes (5 minutes).
- [ ] Après des clics, une sauvegarde périodique est observée sans fermer l’application.
- [ ] Sans changement pendant plus de 5 minutes, aucune réécriture périodique n’est observée.
- [ ] Fermer immédiatement après des clics déclenche la sauvegarde finale, sans attendre le réveil périodique.
- [ ] Fermer sans changement depuis la dernière sauvegarde ne réécrit pas le fichier.
- [ ] La sauvegarde chiffrée et sa copie de récupération conservent le total.
- [ ] Fermer l’application arrête le comptage et le thread de capture.
- [ ] La performance du hook et le positionnement de la fenêtre sont consignés.

## D. Interface compacte, déplacement et options

- [ ] La fenêtre principale mesure au maximum **168 × 72 points logiques**, avec la conversion physique consignée.
- [ ] Le total, `CLICS`, `iWD`, Reset et la roue dentée restent visibles et utilisables.
- [ ] Le visuel provisoire réduit est placé sous le compteur.
- [ ] Glisser la zone `iWD` déplace la fenêtre lors de plusieurs essais successifs.
- [ ] La roue dentée ouvre et ferme les options.
- [ ] Si les fenêtres secondaires natives sont indisponibles, le repli compact reste lisible et utilisable.
- [ ] Les options restent accolées au-dessus de la fenêtre principale lorsqu’elle est déplacée.
- [ ] Près du bord supérieur, le repli des options sous la fenêtre principale est observé.
- [ ] La case `Toujours au-dessus`, cochée au lancement, est décochée puis recochée, avec un clic dans une autre application à chaque étape. L’effet réel est consigné séparément de l’état de la case.
- [ ] Le comportement avec un jeu fenêtré, borderless et plein écran est consigné sans garantie préalable.
- [ ] Les messages d’erreur restent lisibles ou accessibles par survol.

**Tant que ce protocole n’est pas exécuté, le backend Windows reste compilé et testé automatiquement, mais pas validé interactivement.**
