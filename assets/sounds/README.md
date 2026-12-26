# Sons

Quatre fichiers sont embarqués dans l’application :

- `homm3-levelup.wav` : badges **Classiques** (rangs 1 à 11) ;
- `win-battle.mp3` : badges **Ultra Collector** (rangs 12 à 18) ;
- `win-scenario.mp3` : badge **Ultime** (rang 19) ;
- `Alarme-3x-atelier.wav` : alarme du couvercle Reset, avec trois alarmes déjà enchaînées dans le fichier fourni.

L’interrupteur **« Activer les sons de passage de palier »**, placé sous le sélecteur Compact/Normal, est activé par défaut et ne vaut que pour la session. Il concerne uniquement les trois sons de badges et reste indépendant de l’alarme du couvercle. Les transitions du total partagé vivant déclenchent le son, pour un clic natif comme pour une saisie admin. Plusieurs paliers franchis entre deux rafraîchissements ne produisent que le son du plus haut ; une diminution ou un total identique n’en produit aucun.

## Alarme du couvercle

Les anciennes alarmes `reset-cover-alarm.mp3` et `softer-danger-alarm.mp3`, leurs enveloppes Base64 et leurs boucles sont supprimées de `release/V1`.

À l’ouverture du couvercle par `open here`, le fichier `Alarme-3x-atelier.wav` est programmé en **une seule lecture**, sans boucle. Toute fermeture effective du couvercle ou du flux Reset arrête l’alarme. Les chemins explicites à vérifier sont les suivants :

- `open here` referme le couvercle et arrête l’alarme ;
- fermer les Options par la croix ou la roue referme tout le flux Reset, couvercle et confirmation compris, et arrête l’alarme ;
- un Reset réussi ferme automatiquement les Options et arrête l’alarme.

Ouvrir la confirmation, saisir une valeur incorrecte ou échouer le Reset ne demande pas l’arrêt de l’alarme. La lecture en cours suit alors son cours jusqu’à la fin du fichier, sans reprise en boucle. Les anciens paliers logiques de **1 000** et **10 000** clics sont conservés sans leur ajouter de son.

## Enveloppes ASCII temporaires

Pour éviter la corruption des binaires par l’outil de push, une enveloppe `assets/sounds/*.b64` précède chaque fichier audio. **Quatre enveloppes** sont actuellement suivies sur `release/V1`. Le workflow de release décode chaque enveloppe vers le fichier sans suffixe et vérifie les empreintes SHA-256 avant les checks Linux et Windows. Le code embarqué utilise toujours les fichiers `.wav` et `.mp3`, jamais les `.b64`.

Le test `embedded_sounds_decode_to_nonempty_samples` vérifie pendant les checks que les quatre fichiers embarqués produisent des échantillons décodés. La validation à l’oreille sur les machines Linux et Windows reste séparée des checks de compilation et de l’analyse technique du WAV. En l’absence de périphérique de sortie, `SoundBoard` journalise l’erreur et reste silencieux sans empêcher le compteur de fonctionner.
