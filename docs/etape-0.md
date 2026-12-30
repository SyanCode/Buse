# Étape 0 : lire l'A1 mini

La sonde lit l'état, prend une image et compte les fichiers à la racine de la carte. Elle n'a aucune commande pour imprimer, chauffer ou bouger.

## Lancer la sonde

Le PC et l'imprimante doivent être sur le même réseau, imprimante allumée. Ne change pas son mode actuel.

Avec Rust installé, depuis le dépôt :

```bash
cargo run --release --bin buse-probe
```

Sinon, télécharge `buse-probe-windows` en bas de la dernière exécution réussie dans l'onglet Actions de GitHub. Le programme n'est pas signé, donc Windows peut afficher un avertissement.

Si Windows demande une autorisation réseau, accepte pour les réseaux privés. Le tout dure environ deux minutes et demie.

## Vérifier

1. Les températures affichées correspondent à l'écran de l'imprimante.
2. `camera.jpg` s'ouvre et montre le plateau.
3. Le mode développeur affiché est le bon.

## Résultats

Ils vont dans `%LOCALAPPDATA%\Buse\sonde-…`, hors du dépôt.

| Fichier | Contenu |
|---|---|
| `rapport.md` | Ce qui a marché ou échoué |
| `messages.jsonl` | Les messages de l'imprimante, identifiants et noms de fichiers masqués |
| `camera.jpg` | L'image. Elle montre ta pièce : garde-la pour toi si tu veux. |

Le masquage repose sur les champs connus. Relis `messages.jsonl` avant de le partager.
