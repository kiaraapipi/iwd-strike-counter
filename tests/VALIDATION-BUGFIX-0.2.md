# Validation des correctifs de `release/0.2`

## Portée des preuves

Ce document concerne uniquement la candidate **0.2** et la branche `bugfix/0.2-counter-window-fixes`, créée depuis le commit de préparation `ebb01727335422c79cd017b478a08f43b74e0c17`. Il ne reprend ni les checks de l’ancienne feature, ni ceux de `0.1.0-test.2` ou `0.1.0-test.3`.

Le SHA de la tête effectivement testée, les identifiants des runs Format/Linux/Windows et le commit de fusion sont consignés dans le corps de la PR de bugfix. Cette répartition évite de figer dans un commit des preuves qui changeraient à chaque nouvelle tête. Les jobs verts ne valident ni une souris physique, ni le rendu natif, ni le comportement du gestionnaire de fenêtres.

## Contrôles automatiques requis

- [ ] Format Rust réussi sur la tête de la PR de bugfix.
- [ ] Linux stable réussi sur cette même tête : tests, Clippy avec `-D warnings` et build release selon le workflow.
- [ ] Windows stable réussi sur cette même tête avec les mêmes étapes automatiques.
- [ ] Fichiers modifiés relus après le run, sans réutiliser les artefacts d’une autre release.

Les tests présents dans le code couvrent notamment l’incrément dans `SharedState` sans lecture de la file UI, la concurrence de plusieurs threads de capture, la conservation de l’époque, le clic ignoré, le débordement, les dimensions normales, le layout réduit et le parsing des backends Linux. Leur présence dans le code ne doit pas être confondue avec leur exécution réussie sur la tête de la PR.

## Essais interactifs toujours requis

Toutes les cases des protocoles restent décochées tant que l’utilisateur ne les a pas exécutées :

- [tests/ACCEPTATION-LINUX.md](ACCEPTATION-LINUX.md) ;
- [tests/ACCEPTATION-WINDOWS.md](ACCEPTATION-WINDOWS.md).

Il reste notamment à rejouer les ouvertures et fermetures répétées, les clics pendant les Options, la fermeture par la croix et par la roue, les dimensions physiques réelles, la transparence, le glissement, la fluidité de 180 ms et le défaut **Toujours au-dessus**. Sous Linux, les chemins X11/XWayland et Wayland natif doivent être distingués dans le compte rendu.

**Aucune correction interactive n’est déclarée validée par les seuls jobs verts.** Les ZIP et leurs empreintes devront également être contrôlés séparément lors de la candidate livrée : un job d’upload vert ne prouve pas le contenu des archives.
