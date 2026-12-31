# Lot 6 - Recette sur vrai LAN V2

**Statut : protocole préparé, non exécuté.** Il faut au moins deux instances V2 réelles, dont une sous Linux et une sous Windows. Aucun pair V1 ne doit être testé : la V1 actuelle n'a pas de réseau.

## A. Préparation et contrat sur le fil

- [ ] Consigner les commits, OS, adresses IP, profils réseau, règles pare-feu et topologie des deux machines.
- [ ] Utiliser des dossiers de données jetables et des identités distinctes ; sauvegarder toute configuration réelle avant l'essai.
- [ ] Capturer `GET /state` et vérifier exactement les huit champs : `protocol_version`, `instance_id`, `pseudo`, `generation`, `epoch`, `revision`, `clicks`, `clicks_per_hour`.
- [ ] Vérifier `protocol_version: 2`, les types entiers non signés et l'absence de compteur réel, deltas bruts, historique, inventaire et champs inconnus.
- [ ] Couvrir le rejet d'une version future incompatible par les tests de contrat, sans inventer un pair V1 sur le LAN.

## B. Découverte, classement et présence

- [ ] Observer la découverte DNS-SD/mDNS et le premier `GET /state` valide avant l'entrée d'un pair dans le classement.
- [ ] Vérifier le tri par total virtuel décroissant, le départage stable, les clics/h avant le total et les suffixes courts des pseudos dupliqués.
- [ ] Mesurer le polling réel : cible de 5 s panneau fermé et 1 s Classement ouvert, sans confondre cible et mesure.
- [ ] Modifier le pseudo, vérifier sa persistance dans `network.json`, la nouvelle annonce et les trois états d'erreur `NotPersisted`, `Persisted`, `Unknown` lorsque provocables sans dommage.
- [ ] Fermer proprement une instance : observer le goodbye mDNS, le retrait de la ligne et la jointure des threads.
- [ ] Simuler un crash sur une instance jetable : mesurer le retrait après trois échecs et les délais réels de présence.
- [ ] Redémarrer la même instance : vérifier la reprise du total et du taux persistés, le rejet des réponses périmées et l'absence de reconstitution du passé chez les pairs.

## C. Reset et mode dégradé

- [ ] Effectuer un Reset sur une instance et vérifier la nouvelle époque/génération, les compteurs et le taux à zéro chez les pairs.
- [ ] Faire arriver des clics pendant le Reset et vérifier leur conservation dans la nouvelle époque sans double comptage.
- [ ] Couper le réseau ou le pare-feu selon le protocole approuvé : le comptage local continue et le Classement ne montre que la ligne locale avec le diagnostic approprié.
- [ ] Rétablir le réseau et vérifier la reconnexion sans anciens événements rejoués ni sons de badges dupliqués.
- [ ] Tester la règle TCP du programme exact en profil Privé, puis séparément UDP/5353 seulement si `-IncludeMdns` a été justifié.

## D. Mesures

- [ ] Mesurer bande passante et écritures au repos, en comptage, Classement ouvert et pendant les arrivées/départs.
- [ ] Mesurer les délais de découverte, premier état, goodbye, trois échecs, crash et retour, avec horloges et fuseaux consignés.
- [ ] Relever RSS/mémoire Windows et CPU sur chaque machine avec les scripts de mesure séparés.
- [ ] Comparer les résultats aux objectifs sans déclarer les cibles RSS ≤ 40 Mo, CPU ≤ 0,5 % ou démarrage ≤ 2 s atteintes avant mesure.

| Événement | Instance | Horodatage | Délai observé | Preuve capture/journal | Écart |
|---|---|---|---:|---|---|
| Découverte |  |  |  |  |  |
| Premier état |  |  |  |  |  |
| Goodbye |  |  |  |  |  |
| Retrait après crash |  |  |  |  |  |
| Retour |  |  |  |  |  |
| Reset reçu |  |  |  |  |  |
