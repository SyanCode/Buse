# Décisions

## Bibliothèques

| Bibliothèque | Licence | Pourquoi |
|---|---|---|
| `tokio` | MIT | Réseau asynchrone, demandé par le cahier des charges. |
| `rustls`, `tokio-rustls` | MIT, Apache-2.0 ou ISC | TLS avec un vérificateur de certificat à nous, sans dépendre de celui de Windows. |
| `rumqttc` | Apache-2.0 | Client MQTT qui accepte notre configuration TLS. |
| `x509-parser` | MIT ou Apache-2.0 | Lit le nom commun du certificat, que rustls n'expose pas. |
| `serde_json` | MIT ou Apache-2.0 | Lecture des messages de l'imprimante. |
| `socket2` | MIT ou Apache-2.0 | Partage le port des annonces avec un autre logiciel d'impression. |
| `rpassword` | Apache-2.0 | Saisie du code d'accès sans l'afficher. |
| `zeroize` | MIT ou Apache-2.0 | Efface le code d'accès de la mémoire. |
| `rcgen` | MIT ou Apache-2.0 | Certificats de l'imprimante simulée. |
| `jpeg-encoder` | MIT ou Apache-2.0, et IJG | Images de la caméra simulée. |
| `serde` | MIT ou Apache-2.0 | Échanges entre `core`, la fenêtre et la base. |
| `rusqlite` | MIT | Bobines, historique et journal dans un fichier SQLite, compilé avec Buse. |
| `keyring` | MIT ou Apache-2.0 | Code d'accès dans le coffre du système. |
| `reqwest` | MIT ou Apache-2.0 | Télécharge OrcaSlicer et demande la dernière version. |
| `sha2` | MIT ou Apache-2.0 | Empreinte d'OrcaSlicer et du fichier vérifié avant impression. |
| `zip` | MIT | Lit les 3MF et l'archive d'OrcaSlicer. Buse ajoute ses propres limites. |
| `quick-xml` | MIT | Lit le contenu des 3MF. |
| `base64`, `getrandom` | MIT ou Apache-2.0 | Images envoyées à la fenêtre, autorisations tirées au hasard. |
| `interprocess` | 0BSD ou Apache-2.0 | Canal local avec Claude et le navigateur, réservé à l'utilisateur. |
| `tauri`, extensions `dialog`, `opener`, `single-instance` | MIT ou Apache-2.0 | La fenêtre, le choix d'un fichier, l'ouverture d'un lien, une seule fenêtre à la fois. |
| `windows-registry` | MIT ou Apache-2.0 | Déclare le programme du navigateur sous Windows. |
| `tempfile` (tests) | MIT ou Apache-2.0 | Dossiers jetables. |
| `axum` (tests) | MIT | Relie les tests d'écran au vrai `core`. N'est pas livré. |
| `react`, `react-dom` | MIT | L'interface, demandé par le cahier des charges. |
| `three` | MIT | Le plateau en 3D. |
| `@fontsource-variable/hanken-grotesk` | OFL-1.1 | La police, embarquée. |
| `@tauri-apps/*` | MIT ou Apache-2.0 | Côté fenêtre de Tauri. Versions fixées sur celles du Rust, sinon la construction échoue. |
| `vite`, `vitest`, `typescript`, `@playwright/test` | MIT, Apache-2.0 | Construction et tests. Ne sont pas livrés. |

## Choix

**`ring` plutôt que `aws-lc-rs`.** rustls le déclare déprécié, car il n'a pas d'échange de clés post-quantique. Buse s'en sert avec l'imprimante, OrcaSlicer et GitHub, sans secret qui doive tenir des décennies, et `ring` se compile sous Windows sans outil en plus. À revoir si rustls le retire.

**FTPS écrit à la main.** Lister et envoyer demandent une dizaine de commandes, avec la même vérification TLS que le reste. La sonde n'a pas l'envoi.

**Pas de reconnexion dans la sonde.** Chaque demande part une seule fois, et une coupure apparaît dans le rapport.

**Certificats racines embarqués.** Ils viennent de `resources/cert/printer.cer`, dans le dépôt officiel de Bambu Studio. La copie d'OpenBambuAPI est identique.

**OrcaSlicer 2.5.5, téléchargé au premier besoin.** 200 Mo dans l'installateur seraient lourds, et il reste un programme séparé. Buse connaît la taille et l'empreinte exactes de l'archive et refuse toute autre. Un OrcaSlicer déjà installé n'est pas utilisé, car sa version peut donner un autre résultat.

**Profils aplatis dans le dépôt.** La ligne de commande ne résout pas l'héritage des profils. Buse embarque ceux de l'A1 mini, déjà aplatis, et des tests relisent les températures obtenues pour chaque matière.

**Relire le G-code.** Buse ne croit pas ce qu'il a demandé au moteur : il relit les températures, la matière et l'imprimante dans le fichier produit, avant chaque impression.

**Aucun adaptateur de site.** MakerWorld, Thingiverse, Cults3D et MyMiniFactory ont refusé la lecture automatique de leurs conditions (erreur 403). Celles de Printables et de Thangs ne donnent pas d'accord clair. L'extension n'ajoute donc aucun bouton dans les pages et ne lit ni auteur ni licence : clic droit, ou liste des téléchargements récents. Un adaptateur demande que Syan lise les conditions du site.

**Pas de STEP.** Buse ne sait pas l'ouvrir. L'extension ne le propose pas non plus.

**Mises à jour sans installation automatique.** Réglages demande la dernière version à GitHub, au clic, et ouvre la page. L'installation automatique exige une clé de signature que seul Syan peut créer et garder.

**Données séparées du programme.** Sous Windows, le programme est dans `%LOCALAPPDATA%\Buse` et les données dans `%LOCALAPPDATA%\io.github.syancode.buse`. Désinstaller Buse n'efface pas les bobines et l'historique, sauf si tu coches la case.

**Skill unslop dans `.claude/skills`.** Copié tel quel, avec sa licence, pour que les prochains écrans suivent la même méthode.
