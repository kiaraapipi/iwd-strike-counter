# Sons

Trois fichiers sont embarqués dans l’application :

- `homm3-levelup.wav` : badges **Classiques** (rangs 1 à 11) ;
- `win-battle.mp3` : badges **Ultra Collector** (rangs 12 à 18) ;
- `win-scenario.mp3` : badge **Ultime** (rang 19).

L’interrupteur **« Activer les sons de passage de palier »**, placé sous le sélecteur Compact/Normal, est activé par défaut et ne vaut que pour la session. Les transitions du total partagé vivant déclenchent le son, pour un clic natif comme pour une saisie admin. Plusieurs paliers franchis entre deux rafraîchissements ne produisent que le son du plus haut ; une diminution ou un total identique n’en produit aucun.

Les anciennes alarmes `reset-cover-alarm.mp3` et `softer-danger-alarm.mp3`, leurs enveloppes Base64 et leurs boucles sont supprimées de `release/V1`. Cette tête ne joue donc aucun son à l’ouverture du couvercle. Le nouveau fichier unique n’a pas encore été fourni : il contiendra déjà trois alarmes, sera joué une seule fois à l’ouverture par `open here`, sans boucle, et ne sera interrompu que lorsque `open here` fermera le couvercle. Ni la fermeture des Paramètres ni un Reset réussi ne devront l’interrompre. Ces règles futures restent à implémenter et à tester à réception du fichier.

Les anciens paliers logiques de **1 000** et **10 000 clics** sont conservés sans leur ajouter de son.

## Enveloppes ASCII temporaires

Pour éviter la corruption des binaires par l’outil de push, une enveloppe `assets/sounds/*.b64` précède chaque fichier audio. **Trois enveloppes** sont actuellement suivies sur `release/V1`. Le workflow de release décode chaque enveloppe vers le fichier sans suffixe et vérifie les empreintes SHA-256 avant les checks Linux et Windows. Le code embarqué utilise toujours les fichiers `.wav` et `.mp3`, jamais les `.b64`.

Le test `embedded_sounds_decode_to_nonempty_samples` vérifie pendant les checks que les trois sons embarqués produisent des échantillons décodés. La validation à l’oreille sur les machines Linux et Windows reste séparée des checks de compilation. En l’absence de périphérique de sortie, `SoundBoard` journalise l’erreur et reste silencieux sans empêcher le compteur de fonctionner.
