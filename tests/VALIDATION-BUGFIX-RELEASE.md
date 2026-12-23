# Validation des correctifs de `release/0.1.0-test.3`

## Portée des preuves

Ce document distingue les résultats automatiques obtenus sur GitHub Actions des essais interactifs restant à exécuter sur les machines Linux et Windows. Il ne reprend ni les checks de l’ancienne feature, ni ceux de l’ancienne candidate `0.1.0-test.2`.

## PR #14 : compteur indépendant de la boucle graphique

- PR : [kiaraapipi/iwd-strike-counter#14](https://github.com/kiaraapipi/iwd-strike-counter/pull/14).
- Tête validée : `bc15f5668440e5e9649e8dd1ad6bde59bb4427ee`.
- Run : [51380525717](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51380525717).
- [Format Rust](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51380525717/job/158749002452) : **success**.
- [Linux stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51380525717/job/158749001757) : **success**, incluant les tests, Clippy avec `-D warnings` et le build release définis par le workflow.
- [Windows stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51380525717/job/158749002283) : **success**, avec les mêmes étapes automatiques.
- Fusion dans la release : commit `0497f5c44b90d1e2808e4794f486d0057e2cc132`.

Les tests automatiques couvrent notamment l’incrément sans lecture de la file UI, la concurrence de quatre threads, l’époque, le clic ignoré et le débordement. Ils ne prouvent pas le comportement d’une souris physique après dix ouvertures et fermetures réelles des Options.

## PR #15 : dimensions, layout et backend fenêtre

- PR : [kiaraapipi/iwd-strike-counter#15](https://github.com/kiaraapipi/iwd-strike-counter/pull/15).
- Tête du code validé : `38064b521fbc9ac4da12974bc7a2322ddd08fd0e`.
- Run : [51383668278](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51383668278).
- [Format Rust](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51383668278/job/158759909042) : **success**.
- [Linux stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51383668278/job/158759909650) : **success**, incluant les tests, Clippy avec `-D warnings` et le build release définis par le workflow.
- [Windows stable](https://github.com/kiaraapipi/iwd-strike-counter/actions/runs/51383668278/job/158759909622) : **success**, avec les mêmes étapes automatiques.

Les tests de cette tête vérifient les dimensions **210 × 120**, **210 × 140** et **210 × 260** à l’échelle 1, le layout réduit avec un compteur de **54 points**, le balayage des hauteurs disponibles, l’animation Wayland de **0 à 42 points**, le parsing des backends et les environnements manquants.

Le présent document et ses renvois documentaires sont ajoutés après ce run. Les checks de la tête contenant ce document sont consignés séparément dans la PR #15. Ils ne sont pas confondus avec les preuves du code `38064b52` ci-dessus.

## Essais interactifs toujours requis

Toutes les cases des protocoles restent décochées :

- [tests/ACCEPTATION-LINUX.md](ACCEPTATION-LINUX.md) ;
- [tests/ACCEPTATION-WINDOWS.md](ACCEPTATION-WINDOWS.md).

Il reste notamment à rejouer les ouvertures et fermetures répétées, les clics pendant les Options, la fermeture par la croix et par la roue, les dimensions physiques réelles, la transparence, le glissement, la fluidité de 180 ms et le défaut **Toujours au-dessus**. Sous Linux, les chemins X11/XWayland et Wayland natif doivent être distingués dans le compte rendu.

**Aucune correction interactive n’est déclarée validée par les seuls jobs verts.** Les ZIP et leurs empreintes devront également être contrôlés séparément lors de la candidate livrée : un job d’upload vert ne prouve pas le contenu des archives.
