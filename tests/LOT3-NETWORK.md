# Lot 3 : protocole V2 et registre de pairs

## Statut à la rédaction

- Branche : `feature/lots3-4`, créée depuis `develop` au commit `517b3ef2274fb24fd4cb67393ad19c1032f9ce09`.
- Base : PR #29 fusionnée dans `develop` ; workflow CI #145 terminé avec succès en 2 min 17 s lors de sa consultation.
- Ce document est rédigé **avant le push groupé des lots 3 et 4**. Les résultats de CI du nouveau commit devront être consignés après lecture directe, sans reprendre les compteurs des lots précédents.
- Le workflow `CI` ne se déclenche pas sur un simple push de `feature/*`. Une PR vers `develop` ou un `workflow_dispatch` explicitement autorisé sera nécessaire pour obtenir ces preuves.
- Git, Cargo, Rustc, Rustfmt et Rustup sont absents de l’environnement local. Le code est donc **non compilé, non exécuté et non validé par Rustfmt ou Clippy localement**.
- Le runtime V2 reste isolé. Son câblage vivant avec le domaine, le repository et l’IHM est explicitement réservé au lot 5.

## Implémentation écrite

### Contrat HTTP

`GET /state` utilise un JSON strict à huit champs : `protocol_version`, `instance_id`, `pseudo`, `generation`, `epoch`, `revision`, `clicks` et `clicks_per_hour`.

- La version est décodée avant la validation de la charge V2.
- Les champs inconnus, manquants ou dupliqués sont refusés par le contrat serde et ses tests.
- Les clics réels, deltas bruts, historique du taux et inventaire ne sont pas sérialisés.
- `LocalState::from_domain` lit un instantané explicite de `DomainState` ; aucune métadonnée V2 n’est fabriquée depuis le compteur V1.
- Le démarrage de l’ancien runtime de protocole 1 est retiré de `main.rs` afin de ne pas annoncer un faux état V2.

### Pairs, ordre et présence

- Les pairs sont séparés en `Pending`, `Compatible` et `Incompatible`.
- Un pair découvert n’entre au classement qu’après un premier état HTTP V2 valide.
- Les révisions anciennes et les conflits à métadonnées égales sont rejetés.
- Un Reset exige une nouvelle époque, une génération supérieure et une révision supérieure.
- Un changement de pseudo seul est accepté sans consommer une révision du domaine ; une modification des clics ou du taux à révision identique reste désordonnée.
- Les tombstones bornés filtrent les anciennes réponses lors d’une reconnexion.
- Le goodbye mDNS retire le pair ; trois échecs de polling provoquent son retrait.
- Les versions incompatibles restent visibles pour le diagnostic, jamais dans le classement ni dans les cibles V2.

### Polling et identité

- Cibles de rythme début-à-début : 5 s panneau fermé et 1 s Classement ouvert, sans backoff exponentiel.
- Le timeout HTTP est de 800 ms ; les rythmes et délais réels restent à mesurer sur LAN.
- Le pseudo est validé puis persisté dans `network.json` par fichier temporaire privé, `sync_all`, relecture, renommage et synchronisation du dossier Unix.
- L’identité et l’annonce mDNS sont mises à jour après la persistance ; une nouvelle annonce est demandée par `set_pseudo`.

## Tests écrits, non exécutés localement

Quarante tests `#[test]` sont présents dans `src/net.rs`, couvrant notamment :

- codec DNS/mDNS, requêtes, annonces et goodbyes ;
- contrat JSON exact, champs interdits et doublons ;
- décodage des versions et diagnostic d’incompatibilité ;
- arrivée, attente du premier état, départ et reconnexion ;
- réponses périmées, désordonnées, Reset et changement de pseudo seul ;
- retrait après trois échecs et conservation du compteur d’échecs lors des annonces périodiques ;
- tri par total puis identifiant stable ;
- persistance et validation de `network.json` ;
- serveur et client HTTP, routes, en-têtes et polling groupé.

Le contrôle lexical Python rejoué ne trouve ni délimiteur invalide, ni nom de test dupliqué, ni marqueur de conflit. Il ne constitue **ni une analyse syntaxique Rust complète, ni une compilation, ni une exécution des tests**.

## Limites et validations restantes

- Aucune compilation ou exécution Rust locale ; aucun résultat CI du nouveau commit n’est encore consigné ici.
- Aucun vrai LAN, Avahi, pare-feu, crash, goodbye ou chronométrage de présence n’a été testé sur machine.
- Aucun `NetworkHandle::spawn` de bout en bout n’est exécuté par les tests unitaires écrits.
- Linux, Windows, Rust 1.75, Clippy et Rustfmt doivent être lus sur la CI du commit candidat.
- La synchronisation du dossier après `rename` reste sans effet sous Windows ; une panne post-`rename` doit encore être distinguée d’un échec avant commit.
- Le câblage vivant, la modification du pseudo depuis les Paramètres et le mode local réel sont au lot 5 ; les recettes LAN et mesures sont aux lots 6 et 7.

## Références

- [PR #29, lots 0 à 2](https://github.com/kiaraapipi/iwd-strike-counter/pull/29)
- [Commit de base dans develop](https://github.com/kiaraapipi/iwd-strike-counter/commit/517b3ef2274fb24fd4cb67393ad19c1032f9ce09)
- [Workflows du dépôt](https://github.com/kiaraapipi/iwd-strike-counter/actions)
- [CDC 0.37](https://docs.google.com/document/d/1s2Vgz57nxcakFPE5m3rK6riykgYalGvx/edit?usp=drivesdk&ouid=113241019198746957329&rtpof=true&sd=true), sections 1.5, 9.2 et 9.3.
