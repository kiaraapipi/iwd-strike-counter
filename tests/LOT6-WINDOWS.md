# Lot 6 - Recette Windows V2

**Statut : protocole préparé localement, non exécuté.** Aucune case n'est cochée. Un build Windows, même vert, ne validera ni le hook, ni le GPU, ni le trousseau interactif, ni le pare-feu, ni le rendu.

## A. Build et démarrage

- [ ] Identifier le commit, Windows, le GPU, le pilote, la résolution, le DPI et le niveau d'intégrité du processus.
- [ ] Exécuter Rustfmt, les tests stable, Clippy avec `-D warnings`, puis les tests et le build release Rust 1.75.0 si cette toolchain reste dans la matrice CI.
- [ ] Vérifier que le diagnostic OpenGL/GLSL précède le chargement de `state.v2` et le démarrage du réseau.
- [ ] Vérifier qu'un contexte graphique insuffisant ne démarre ni capture, ni saver, ni réseau.
- [ ] Vérifier que les fichiers V1 sentinelles sont ignorés et préservés.
- [ ] Provoquer une indisponibilité réseau sur une configuration jetable et vérifier le comptage local sans faux participants.

## B. Capture physique et injectée

- [ ] Compter exactement un clic par appui gauche ou droit physique, y compris pendant les panneaux, transitions et changements de mode.
- [ ] Vérifier que relâchements, mouvements, molette et bouton central n'ajoutent rien.
- [ ] Contrôler dans le journal du hook les deux notifications `DOWN` d'un double-clic, sans ajout d'un message `DBLCLK`.
- [ ] Après approbation séparée de l'outil d'injection, vérifier qu'un clic gauche, droit ou double-clic injecté n'ajoute rien.
- [ ] Tester si possible un injecteur de niveau d'intégrité inférieur sans affaiblir la sécurité du compte.
- [ ] Vérifier qu'un clic physique fonctionne encore après les injections et que la fermeture arrête le hook et ses threads.

## C. Reset, admin, badges et sons

- [ ] Tester tout le clavier du couvercle et de la confirmation, l'alarme et chacun de ses arrêts à l'oreille.
- [ ] Vérifier l'ordre du clic CONFIRMER capturé, du total vivant lu, de la comparaison et de la transaction, sans double comptage IHM.
- [ ] Injecter des clics physiques pendant la persistance du Reset et vérifier leur appartenance à la nouvelle époque.
- [ ] Sur capability admin éligible et dossier jetable, tester les ajustements signés jusqu'à `u64::MAX`, le taux signé et le compteur réel inchangé.
- [ ] Vérifier la conservation des badges après diminution et l'absence de rejeu lors d'une remontée ou d'un rollback.
- [ ] Contrôler les 19 badges, descriptions, PNG, halos, sons par rareté, sac conditionnel, grille, scroll et overlay 128 px.

## D. Persistance et trousseau

- [ ] Vérifier le trousseau Windows interactif et l'absence de repli en clair.
- [ ] Tester sauvegarde périodique, absence d'écriture dirty absente, sauvegarde finale, réouverture et récupération sur copies jetables.
- [ ] Tester altération, mauvaise clé, troncature, backup corrompu, quarantaine, régression de séquence et Reset avec nouvelle clé.
- [ ] Vérifier l'alerte de 80 % et la limite de 262 144 octets sans interruption du comptage, sans remplacement partiel et sans export.
- [ ] Mesurer la latence synchrone d'écriture/relecture du pseudo dans le thread IHM et consigner tout blocage.

## E. Pare-feu préparé, non appliqué automatiquement

- [ ] Confirmer que le réseau de test est bien en profil **Privé** et que le binaire testé est celui dont le chemin est fourni au script.
- [ ] Exécuter d'abord la prévisualisation sans `-Apply`, puis consigner la règle TCP proposée pour le programme exact et `LocalPort Any`, rendue nécessaire par le port HTTP dynamique annoncé en SRV.
- [ ] Ne pas utiliser de règle figée sur un ancien port éphémère et ne pas ouvrir les profils Public ou Domain.
- [ ] N'ajouter `-IncludeMdns` que si la recette démontre un besoin UDP/5353 distinct ; ne pas présumer que ce port couvre le repli éphémère mDNS.
- [ ] Après revue et élévation explicite, appliquer avec `-Apply`, puis tester le LAN. Le script refuse d'écraser une règle de même nom existante.
- [ ] Consigner toute règle créée et sa suppression manuelle éventuelle après la recette ; aucune suppression n'est automatisée.

```powershell
powershell -File scripts/Show-IwdFirewallRule.ps1 -ProgramPath .\target\release\iwd-clicker-counter.exe
```

## F. IHM native et ressources

- [ ] Comparer les panneaux, la transparence, les marges, les ombres, le DPI, le glissement, l'ancrage et le toujours-au-dessus à la maquette.
- [ ] Tester les clics sur toutes les zones, y compris les marges transparentes, sans laisser une zone invisible intercepter le bureau sans arbitrage.
- [ ] Mesurer au repos, en comptage, panneaux ouverts, LAN et après Reset : mémoire, CPU, écritures, bande passante et démarrage.
- [ ] Nommer le compteur mémoire utilisé. Ne pas assimiler `WorkingSet64` au RSS Linux ni à la mémoire privée exclusive.
- [ ] Comparer les mesures aux objectifs RSS ≤ 40 Mo, CPU ≤ 0,5 %, paquet ≤ 25 Mo et démarrage ≤ 2 s après arbitrage de la métrique Windows.

```powershell
powershell -File scripts/measure-process.ps1 .\target\release\iwd-clicker-counter.exe
```

| Scénario | Durée | Compteur et maximum mémoire | CPU moyen | Écritures | Bande passante | Démarrage | Écarts |
|---|---:|---:|---:|---:|---:|---:|---|
| Repos |  |  |  |  |  |  |  |
| Comptage |  |  |  |  |  |  |  |
| Panneaux ouverts |  |  |  |  |  |  |  |
| LAN |  |  |  |  |  |  |  |
| Après Reset |  |  |  |  |  |  |  |
