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
| `rcgen` (tests) | MIT ou Apache-2.0 | Certificats de la fausse imprimante. |

## Choix

**`ring` plutôt que `aws-lc-rs`.** rustls le déclare déprécié, car il n'a pas d'échange de clés post-quantique. Buse ne s'en sert qu'avec l'imprimante, sur le réseau local, et `ring` se compile sous Windows sans outil en plus. À revoir si rustls le retire.

**FTPS écrit à la main pour l'étape 0.** Lister un dossier demande huit commandes. Une bibliothèque aurait apporté l'envoi et la suppression, dont la sonde ne doit pas disposer. Le choix se refera à l'étape 4.

**Pas de reconnexion dans la sonde.** Chaque demande part une seule fois, et une coupure apparaît dans le rapport.

**Certificats racines embarqués.** Ils viennent de `resources/cert/printer.cer`, dans le dépôt officiel de Bambu Studio. La copie d'OpenBambuAPI est identique.
