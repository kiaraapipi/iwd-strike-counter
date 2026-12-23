
## Validation locale de la candidate 0.1.0-test.3

### Base et isolation GitFlow

- Base directe : `develop` au commit de fusion `0a517aadcac057bf40f464ae26296e03c8e346b5`, issu de la PR #11.
- Tête de feature intégrée : `9a1e251ce63cb466082012449fa0b54006190ef7`.
- Branche de release : `release/0.1.0-test.3`, créée depuis cette base après intégration.
- Les 33 fichiers de la copie de départ ont été comparés au `develop` distant avant les modifications de release, sans différence.
- Ni la tête invalide `8705a734e6c464da0142a30abfba714213ced73a`, ni les checks ou artefacts de `0.1.0-test.2` ne servent de base ou de preuve à cette candidate.

### Périmètre observé avant poussée

Six fichiers existants sont modifiés : `Cargo.toml`, `src/main.rs`, `scripts/package_test_release.py`, `README.md`, `DEVELOPPEMENT.md` et `ROADMAP-V1.md`. Deux documents sont ajoutés : les notes `RELEASE-NOTES-0.1.0-test.3.md` et le présent fichier. `SHA256SUMS.txt` est ensuite régénéré, soit neuf fichiers modifiés ou ajoutés au total.

- Le diff de `Cargo.toml` ne change que la version vers `0.1.0-test.3`.
- Le diff de `src/main.rs` ne change que la ligne d’aide avec la version et le statut de candidate. Le défaut de sauvegarde reste `300, 5 min`.
- Le diff du packager ajoute uniquement `ROADMAP-V1.md` aux sources du ZIP.
- `src/app.rs` et tous les autres fichiers de capture, de stockage, de sauvegarde et de logique sont identiques à la base intégrée.
- `tests/VALIDATION-CI.md` et `tests/VALIDATION-STATIQUE.md` sont conservés sans réécriture. Les preuves de la feature restent dans `tests/VALIDATION-IHM-ATTACHED.md`.

### Tests jetables du packager

Un script de test jetable externe au dépôt a exécuté **78 contrôles, tous réussis**, avec de faux binaires placés hors du dépôt :

- création des ZIP Linux et Windows avec les noms `0.1.0-test.3` attendus ;
- présence du binaire factice, du README, de la roadmap, des notes et du protocole de la plateforme ;
- présence des scripts et de la règle udev sous Linux uniquement ;
- liste exacte des entrées, chemins relatifs sûrs, horodatage ZIP fixe et contrôle CRC ;
- vérification de chaque empreinte du manifeste interne et de l’empreinte externe du ZIP ;
- production de ZIP identiques lors de deux exécutions avec les mêmes entrées ;
- rejet d’une version invalide, d’une plateforme invalide, d’un binaire absent et de notes de version absentes ;
- absence de modification de l’ensemble des fichiers du dépôt pendant ces essais.

Le résultat détaillé est conservé hors du dépôt dans un rapport JSON de validation.

**Ces essais utilisent de faux binaires. Ils ne constituent ni une compilation Rust, ni de vrais paquets à télécharger, ni une validation interactive.**

### Manifeste et checks de la tête de release

Après l’ajout du présent document, la copie contient **35 fichiers**. `SHA256SUMS.txt` couvre les **34 fichiers** autres que lui-même et est vérifié avec :

```bash
sha256sum -c SHA256SUMS.txt
```

La poussée de ces fichiers crée la tête de release. Les checks Format, Linux et Windows doivent réussir sur cette tête avant de présenter les artefacts à l’utilisateur. Leurs résultats finaux et les liens du run sont consignés dans la PR de release, sans réutiliser ceux de la feature.

### Limites interactives

- L’environnement local ne contient ni `cargo`, ni `rustc`, ni `rustfmt`, ni session graphique, ni souris physique exposée.
- Les coins arrondis, la transparence, la roue rose à 35°, la fluidité des 180 ms, l’ancrage, le glissement et les couleurs réelles du Reset restent à observer sous Linux et Windows.
- La fidélité pixel par pixel à la maquette n’est pas affirmée.
- **Le défaut « Toujours au-dessus » reste non résolu** : la logique native est inchangée et les autres fenêtres peuvent encore masquer le compteur.
- Toutes les cases des notes, de la roadmap et des protocoles d’acceptation restent décochées. `main` ne doit pas recevoir cette release sans validation interactive explicite.
