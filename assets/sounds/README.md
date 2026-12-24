# Sons

Quatre fichiers sont embarqués dans l’application :

- `homm3-levelup.wav` : badges **Classiques** (rangs 1 à 11) ;
- `win-battle.mp3` : badges **Ultra Collector** (rangs 12 à 18) ;
- `win-scenario.mp3` : badge **Ultime** (rang 19) ;
- `softer-danger-alarm.mp3` : alarme du couvercle du Reset, indépendante du réglage des sons de badges.

L’interrupteur **« Activer les sons de passage de palier »**, placé sous le sélecteur Compact/Normal, est activé par défaut et ne vaut que pour la session. Il ne coupe pas l’alarme du Reset.

À l’ouverture du couvercle, l’alarme est jouée **une seule fois, sans boucle**. Sa fermeture l’arrête. Si un Reset réussit pendant la lecture, le son est détaché pour aller jusqu’à sa fin, toujours sans boucle. Les anciens paliers logiques de **1 000** et **10 000 clics** sont conservés sans leur ajouter de son.

## Enveloppes ASCII temporaires

Pour éviter la corruption des binaires par l’outil de push, une enveloppe `assets/sounds/*.b64` peut précéder le fichier audio. Le workflow de branche décode chaque enveloppe vers le fichier sans suffixe, vérifie les empreintes SHA-256, puis enregistre les binaires avant les checks Linux et Windows. Les enveloppes sont retirées après contrôle ; le code embarqué utilise toujours les fichiers `.wav` et `.mp3`, jamais les `.b64`.

La validation à l’oreille sur les machines Linux et Windows reste séparée des checks de compilation. En l’absence de périphérique de sortie, `SoundBoard` journalise l’erreur et reste silencieux sans empêcher le compteur de fonctionner.
