# Buse

Buse prépare, lance et suit une impression 3D sur une Bambu Lab A1 mini. L'application parle à l'imprimante sur ton réseau local, sans compte et sans cloud.

> **État : pas encore essayé sur une vraie A1 mini.** Tout ce qui touche à l'imprimante est testé sur simulateur. La découpe, elle, passe par le vrai OrcaSlicer. Commence par [le premier branchement](docs/premier-branchement.md).

![Préparer : un pot sur le plateau, la bobine montée et la qualité](docs/images/preparer.png)

![Imprimer : la liste des vérifications avant de lancer](docs/images/verifier.png)

![Suivre : la caméra, la hauteur imprimée et le temps restant](docs/images/suivre.png)

Ces images viennent de l'application, branchée sur son imprimante simulée.

## Ce que fait Buse

- **Préparer.** Ouvre un STL, un 3MF ou un OBJ, choisis la bobine montée et une qualité. Les autres réglages restent dans un volet.
- **Imprimer.** Buse relit le fichier découpé et le compare à la bobine et à l'imprimante. Trois questions restent pour toi, dont « le plateau est vide », à chaque impression.
- **Suivre.** Caméra, hauteur imprimée, temps restant, et une question après la deuxième couche : « Ça colle ? »

Il y a aussi un historique, des guides illustrés, une [extension de navigateur](apps/extension) et un accès pour Claude.

## Sécurité

Une imprimante 3D chauffe à plus de 200 °C et bouge seule. **Reste à côté pendant une impression.**

- Une impression ne part que d'un clic dans Buse, jamais de Claude ni du navigateur.
- Le certificat de l'imprimante et son numéro de série sont vérifiés avant l'envoi du code d'accès.
- Le code d'accès reste dans le coffre du système.
- Buse n'ouvre aucun port vers Internet et n'envoie aucune statistique. Il va sur Internet pour télécharger OrcaSlicer ou chercher une nouvelle version, seulement si tu le demandes.

## Installer sous Windows 11

Aucune version n'est publiée. L'installateur `buse-windows` se trouve en bas de la dernière exécution réussie dans l'onglet [Actions](https://github.com/SyanCode/Buse/actions). Il n'est pas signé, donc Windows peut afficher un avertissement.

Pour lancer ou arrêter une impression, l'imprimante doit être en mode réseau local avec le mode développeur. Ce mode coupe le cloud et l'application mobile de l'imprimante. Sans lui, Buse sert à préparer et à suivre.

## Navigateur

Dans Réglages, « Autoriser le navigateur », puis suis les étapes pour Chrome ou Edge. Un clic droit sur un lien vers un STL, un 3MF ou un OBJ propose alors « Ouvrir dans Buse ». Le modèle arrive dans Préparer. Rien ne se découpe ni ne s'imprime tout seul.

L'extension ne lit aucune page. Vérifie toi-même l'auteur et la licence du modèle.

## Claude

Réglages affiche la configuration à copier dans Claude. Claude peut lire l'état, préparer une pièce et ouvrir l'écran de vérification. La pause, la reprise et la lumière sont coupées par défaut. Chaque appel est écrit dans un journal visible.

## Développer

Il faut Rust et Node 24.

```bash
npm --prefix apps/desktop ci
```

```bash
npm --prefix apps/desktop run tauri dev
```

Tests, avec le vrai OrcaSlicer (200 Mo téléchargés la première fois) :

```bash
BUSE_ORCA=~/buse-orca cargo test --workspace
```

| Dossier | Contenu |
|---|---|
| `apps/desktop` | La fenêtre : Tauri, React, three.js |
| `apps/extension` | L'extension de navigateur |
| `crates/core` | Toutes les règles, dont celles de sécurité |
| `crates/printer` | Le protocole de l'imprimante |
| `crates/slicer` | Le lancement d'OrcaSlicer |
| `crates/simulator` | Une fausse A1 mini, avec le vrai protocole |
| `crates/mcp` | Les programmes que lancent Claude et le navigateur |

À lire : [décisions](docs/decisions.md), [protocole](docs/protocol.md), [design](docs/design.md), [performance](docs/performance.md), [plan](docs/plan.md).

## Licence

Buse est sous [AGPL-3.0](LICENSE). Il lance [OrcaSlicer](https://github.com/OrcaSlicer/OrcaSlicer), un programme séparé, lui aussi sous AGPL-3.0. Les éléments repris d'autres projets sont dans [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

Buse est un projet indépendant, sans lien avec Bambu Lab. Le nom de l'imprimante sert seulement à dire avec quoi il fonctionne.
