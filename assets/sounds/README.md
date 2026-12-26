# Sons

Quatre fichiers sont embarqués dans l’application :

- `homm3-levelup.wav` : badges **Classiques** (rangs 1 à 11) ;
- `win-battle.mp3` : badges **Ultra Collector** (rangs 12 à 18) ;
- `win-scenario.mp3` : badge **Ultime** (rang 19) ;
- `reset-cover-alarm.mp3` : alarme du couvercle du Reset, indépendante du réglage des sons de badges.

`softer-danger-alarm.mp3` est conservée comme archive de l’ancienne alarme. Elle n’est plus embarquée dans le binaire.

L’interrupteur **« Activer les sons de passage de palier »**, placé sous le sélecteur Compact/Normal, est activé par défaut et ne vaut que pour la session. Il ne coupe pas l’alarme du Reset.

À l’ouverture du couvercle, `reset-cover-alarm.mp3` est décodé trois fois et les trois lectures sont ajoutées séquentiellement à la file du même `Sink`. L’alarme effectue donc **trois boucles maximum**, sans chevauchement. Refermer le couvercle ou les Paramètres l’arrête immédiatement. Si un Reset réussit pendant la lecture, le `Sink` est détaché : seules les boucles restantes se terminent, sans en relancer. Les anciens paliers logiques de **1 000** et **10 000 clics** sont conservés sans leur ajouter de son.

## Enveloppes ASCII temporaires

Pour éviter la corruption des binaires par l’outil de push, une enveloppe `assets/sounds/*.b64` peut précéder le fichier audio. Cinq enveloppes sont actuellement suivies, y compris l’archive de l’ancienne alarme. Le workflow décode chaque enveloppe vers le fichier sans suffixe et vérifie les empreintes SHA-256 avant les checks Linux et Windows. Le code embarqué utilise toujours les fichiers `.wav` et `.mp3`, jamais les `.b64`.

Empreinte de la nouvelle alarme : `71c1a1a023da949bfdd24c27450ba14409e5c72ea1dd9e8cd30560b846574621` pour `reset-cover-alarm.mp3`.

Le test `embedded_sounds_decode_to_nonempty_samples` vérifie pendant les checks que les quatre sons embarqués produisent des échantillons décodés. La validation à l’oreille sur les machines Linux et Windows reste séparée des checks de compilation. En l’absence de périphérique de sortie, `SoundBoard` journalise l’erreur et reste silencieux sans empêcher le compteur de fonctionner.
