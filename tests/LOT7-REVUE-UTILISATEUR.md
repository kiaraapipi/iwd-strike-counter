# Lot 7 - Revue utilisateur V2

**Statut : préparation locale seulement.** Cette revue ne peut pas commencer comme validation des résultats tant que les builds, tests et recettes des lots 5 et 6 n'ont pas produit de preuves réelles.

## A. Dossier à présenter

- [ ] Identifier précisément le commit relu, la branche et les journaux CI correspondants.
- [ ] Joindre les résultats Rustfmt, compilation, tests et Clippy réellement exécutés, sans reprendre les compteurs d'un run intermédiaire.
- [ ] Joindre les recettes Linux et Windows séparées, avec machine, GPU, pilote, DPI, backend et limites de chaque essai.
- [ ] Joindre la recette LAN avec au moins une instance Linux et une instance Windows, les captures et les délais mesurés.
- [ ] Présenter les mesures RSS/mémoire, CPU, bande passante, écritures, paquet et démarrage avec leurs méthodes et échantillons.
- [ ] Distinguer clairement objectifs et résultats : RSS ≤ 40 Mo, CPU ≤ 0,5 %, paquet ≤ 25 Mo et démarrage ≤ 2 s ne sont pas acquis par déclaration.

## B. Écarts et risques restants

- [ ] Lister chaque écart visuel, capture, audio, persistance, réseau ou performance avec sa preuve et sa gravité.
- [ ] Confirmer que l'ordre physique CONFIRMER/capture/total vivant a été observé sur les deux OS.
- [ ] Confirmer que les clics pendant Reset, les rollbacks et les anciens événements n'ont provoqué ni perte, ni double comptage, ni rejeu sonore.
- [ ] Confirmer que les fichiers V1 sont restés ignorés et préservés et qu'aucun export de secours n'a été ajouté à la limite de taille.
- [ ] Documenter la latence synchrone du pseudo et toute règle pare-feu créée pendant les recettes.
- [ ] Installer ou conserver les correctifs uniquement après revue groupée et nouvelle autorisation pour tout push.

## C. Décision utilisateur requise

- [ ] **Accepter la candidate pour la suite du processus**, avec les écarts explicitement listés.
- [ ] **Demander des corrections** avant une nouvelle revue.
- [ ] **Refuser la candidate** et consigner les motifs.

La validation visuelle et interactive de l'utilisateur est requise avant toute fusion vers `develop`. Cette case ne peut pas être cochée par l'agent.

## D. Release séparée

Toute création de branche `release/*`, tout tag, paquet final ou publication demande une nouvelle instruction explicite après la revue. Ce document n'autorise ni fusion, ni push, ni tag, ni release, ni suppression de données.

| Décision | Nom | Date | Commit relu | Réserves |
|---|---|---|---|---|
|  |  |  |  |  |
