# Visuels

Les dix emplacements logiques sont définis dans `src/core.rs` :

1. Béret
2. Counter Spell
3. Pince de defuse
4. Stubba
5. Épée
6. FAMAS
7. Logo I Will Deny
8. Patch iWD
9. San Paro
10. Delicia

Pour la v0.3, l’utilisateur a arbitré le maintien des **dix représentations abstraites HTML/CSS de la maquette validée**, sans attendre les images définitives. L’implémentation Rust les recrée avec des primitives `egui` et des meshes. Elle conserve leurs noms, symboles, couleurs et formes générales, mais les dégradés et ombres ne sont pas encore calibrés pixel par pixel contre CSS.

Le cycle change de visuel toutes les **2 000 clics**, en mode Normal uniquement, et revient au premier après le dixième. Aucun graphisme n’est affiché en Compact. Tout remplacement ultérieur par des images définitives constituera un changement visuel à faire valider séparément.

Les écarts connus et les validations restantes sont documentés dans `docs/v0.3-rendering-spike.md`.
