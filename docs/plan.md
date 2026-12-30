# Plan de Buse

## État au 30 décembre 2026

Syan ne peut pas encore tester et a demandé une version aboutie. Les étapes 1 à 7 ont donc été construites à la suite. **Rien n'a été testé sur l'A1 mini.**

| Étape | État | Testé comment |
|---|---|---|
| 0. Preuve | Sonde prête | Simulateur. À lancer sur la vraie machine. |
| 1. Direction visuelle | Choix faits, à valider | [Trois polices, trois logos](design.md) |
| 2. Suivre | Fait | Simulateur, coupures comprises |
| 3. Préparer | Fait, sans STEP | Vrai OrcaSlicer 2.5.5. Pas comparé à son interface. |
| 4. Imprimer | Fait | Simulateur |
| 5. Extension | Clic droit et téléchargements récents | Chromium sous Linux, avec le vrai programme relais. Ni Firefox, ni Chrome sous Windows. |
| 6. MCP | Fait | Vrai programme, client de test. Pas depuis l'application Claude. |
| 7. Finitions | Fait. Installateur non signé, rien n'est publié | Voir [performance](performance.md) |

### Ce qui reste à Syan

1. [Le premier branchement](premier-branchement.md).
2. Dire si la police, le logo et les écrans conviennent.
3. Lire les conditions des sites avant tout bouton dans leurs pages.
4. Créer une clé de signature, pour les mises à jour automatiques.
5. Donner son accord avant toute publication.

Les points incertains du protocole sont dans [protocol.md](protocol.md).

---

La suite est le plan d'origine, écrit avant la première ligne de code et laissé tel quel.

## 1. Ce que les références changent au cahier des charges

| Constat | Source | Conséquence |
|---|---|---|
| Les commandes `print.*` sont refusées sans mode développeur, avec le code `0x05024007`. L'état, la caméra et les fichiers restent lisibles. | bambulab-mcp-v2, essayé par son auteur sur une A1 | Les deux niveaux d'accès prévus sont les bons. |
| Un document d'OpenBambuAPI affirme au contraire qu'un certificat client est exigé, même pour lire l'état. | `cloud-x509-auth.md` | **Contradiction à trancher à l'étape 0.** Ce document explique comment extraire ce certificat du logiciel du constructeur : Buse ne le fera pas. |
| Le champ `print.fun` semble dire si le mode développeur est actif : bit `0x20000000` à 1 = commandes signées exigées, donc mode inactif. | ha-bambulab, `const.py` | On pourrait détecter le niveau sans envoyer de commande. À confirmer. |
| Aucun champ trouvé pour la plaque posée sur une A1 mini. Les sources n'ont pas été lues en entier. | ha-bambulab, BambuStudio | Voir la question de la plaque, section 4. |
| L'A1 mini envoie des états partiels. L'exemple TypeScript les fusionne seulement au premier niveau. | bambulab-mcp-v2, `mqtt.ts` | Une fusion de ce type peut effacer des valeurs imbriquées. Il faut de vrais messages pour écrire la bonne règle. |
| Les profils de Bambu Studio héritent les uns des autres, et sa ligne de commande ne résout pas cet héritage. Le wiki d'OrcaSlicer n'en dit rien. | bambulab-mcp-v2, `slicer.ts` ; wiki OrcaSlicer | Buse aplatit lui-même les profils avant de les passer au moteur. |
| Ni les codes de sortie, ni le format de `--pipe` ne sont documentés. | wiki OrcaSlicer | À établir sur la version choisie, puis à figer par des tests. |
| L'autorité de certification existe en plusieurs racines (`BBL CA`, `BBL CA2 RSA`, `BBL CA2 ECC`). | OpenBambuAPI, `ca_cert.pem` | Embarquer les trois. `BBL CA` expire en avril 2032. |

## 2. Architecture

```
 extension ── native messaging ──┐
 Claude ───── MCP (stdio) ───────┤ relais local
                                 ▼
 React ── commandes Tauri ──► core ──► printer ──► A1 mini
                               │  └──► slicer ───► OrcaSlicer (processus séparé)
                               └─────► SQLite, coffre du système
```

- **`printer`** ne connaît que le protocole. Il publie un état typé, chaque valeur portant sa date de réception. Une valeur absente ou inconnue reste « inconnue », jamais 0.
- **`slicer`** prend un modèle et trois choix, et rend un fichier et ses mesures. Il ignore l'imprimante.
- **`core`** contient toutes les règles. Lui seul peut demander un lancement à `printer`.
- **`simulator`** parle le vrai protocole sur de vrais ports, avec sa propre autorité de certification. Le code testé est celui livré.
- **Navigateur et Claude** démarrent eux-mêmes un petit programme, qui relaie vers Buse par un canal local réservé à l'utilisateur (tube nommé sous Windows). Aucun port réseau n'est ouvert.

### Un lancement ne peut pas contourner les vérifications

1. `core` calcule la liste pour un fichier précis, identifié par son empreinte.
2. Si tout passe, il crée une autorisation à usage unique, valable peu de temps, liée à ce fichier, à cette bobine et à cette imprimante.
3. La confirmation « plateau vide » n'est acceptée que depuis la fenêtre de Buse. Le relais MCP n'a pas de message pour ça.
4. Au clic, `core` relit l'état et refait les vérifications automatiques avant d'envoyer.
5. Si la réponse se perd, Buse **ne renvoie pas** la commande. Il lit l'état et dit ce qu'il sait.

### TLS

Le certificat de l'imprimante porte son numéro de série dans le nom commun, et on s'y connecte par adresse IP. La vérification standard des bibliothèques ne convient donc pas. Buse aura un vérificateur dédié : chaîne valide jusqu'à une racine Bambu Lab, signature de la session, puis nom commun égal au numéro de série attendu. Le code d'accès n'est envoyé qu'après. En cas d'échec, on s'arrête.

## 3. Risques

| Risque | Effet | Réponse |
|---|---|---|
| Lecture impossible sans certificat client | Pas de produit sous cette forme | Étape 0. Si c'est confirmé, on s'arrête. |
| Le constructeur change le protocole ou retire le mode développeur | Plus de lancement depuis Buse | Garder lecture et découpe utilisables seules. Noter la version du micrologiciel testée. |
| Certificat de l'imprimante refusé par la bibliothèque TLS de Rust | Connexion impossible | Étape 0. Solution de repli : OpenSSL avec les mêmes contrôles, jamais une vérification coupée. |
| FTPS : la connexion de données peut exiger la reprise de la session TLS | Envoi de fichiers impossible | Lister un dossier dès l'étape 0, sans rien écrire. |
| Format de `url` incertain pour lancer | Refus, ou mauvais fichier lancé | Essai à l'étape 4 seulement, Syan devant la machine, une valeur à la fois. |
| Envoi lent (environ 200 Ko/s relevés par un tiers en téléchargement) | Longue attente avant l'impression | Vraie progression et annulation. |
| Mémoire : WebView2 compte dans les 250 Mo | Objectif peut-être manqué | Mesurer dès l'étape 2, processus WebView2 compris. |
| Conditions d'utilisation des sites de modèles | Bouton interdit sur certains sites | Les lire avant chaque adaptateur, sinon clic droit seulement. |
| Fichiers 3MF hostiles | Écriture hors du dossier, saturation | Limites de taille et de nombre d'entrées, chemins refusés, G-code personnalisé montré. |

## 4. Points du cahier des charges à préciser

Chaque point a une réponse par défaut, appliquée sauf avis contraire.

- **Plaque compatible.** Si l'imprimante ne dit pas quelle plaque est posée, Buse ne peut pas le vérifier. Par défaut : il compare avec la plaque enregistrée, l'affiche dans la liste, et la fait confirmer avec « plateau vide ».
- **Filament non déclaré sur l'imprimante.** Traité comme une différence : Buse bloque et propose de le déclarer. « Inconnu » ne vaut jamais « correct ».
- **« Ça colle ? » après la deuxième couche.** L'impression continue pendant que la question est posée. Sans réponse, Buse ne l'arrête pas.
- **Fil qui ne sort pas.** Aucun capteur connu ne le prouve. Buse pose la question après un chargement et montre la caméra, sans promettre de détection automatique.

### Les six cas de la première journée

| Cas | Protection | Étape |
|---|---|---|
| 1. PETG découpé en PLA | Températures relues dans le fichier, filament comparé au fichier et à l'imprimante | 3 et 4 |
| 2. Rien ne sort | Question après chargement, photo après la deuxième couche | 4 |
| 3. Filament changé à la réouverture | Bobine montée indépendante du fichier ouvert | 3 |
| 4. Trop de réglages | Trois choix, le reste dans un volet | 3 |
| 5. Objets dans la zone de mouvement | Image de la caméra et confirmation à chaque impression | 4 |
| 6. Pièce restée sur le plateau | Même confirmation, impossible à masquer | 4 |

Chaque cas aura un test qui échoue si la protection disparaît.

## 5. Ordre des étapes

L'ordre du cahier des charges est conservé. Chaque étape attend l'accord de Syan.

| Étape | À essayer | Condition pour continuer |
|---|---|---|
| 0. Preuve | Un programme en console | État et image reçus, TLS vérifié |
| 1. Direction visuelle | Trois écrans, trois polices, trois logos | Syan a choisi |
| 2. Suivre | L'application en lecture seule | Reconnexion et données périmées testées |
| 3. Préparer | Import, 3D, bobines, découpe | Résultat comparé à l'interface d'OrcaSlicer |
| 4. Imprimer | Lancement, pause, arrêt | Simulateur, puis pièce de 1 g avec Syan |
| 5. Extension | MakerWorld et clic droit | Conditions d'utilisation lues |
| 6. MCP | Lecture, préparation, actions en option | Aucun chemin vers un lancement sans clic |
| 7. Finitions | Installateur, guides, historique | Accord avant toute publication |

Le simulateur commence à l'étape 2, à partir des messages enregistrés à l'étape 0. L'intégration continue sous Windows commence à l'étape 0. Le skill unslop est lu, et sera installé à l'étape 1.

## 6. Étape 0 en détail

Un programme en console, `buse-probe`, dans `crates/printer`. Son code de connexion servira ensuite à l'application.

### Ce qu'il fait

1. Écoute les annonces UDP sur 2021 et 1990. Sinon, demande l'adresse IP et le numéro de série.
2. Vérifie le certificat **avant** de demander le code d'accès.
3. Demande le code au clavier, sans l'afficher. Il n'est ni accepté en argument, ni écrit sur le disque.
4. Lit l'état et la version, puis affiche les températures, le filament déclaré et le mode développeur supposé.
5. Écoute deux minutes pour enregistrer de vrais messages partiels.
6. Enregistre une image de la caméra.
7. Liste la racine de la carte par FTPS, sans rien écrire.
8. Écrit un rapport : ce qui marche, ce qui échoue, et l'erreur exacte.

### Ce qu'il ne peut pas faire

Seules deux demandes MQTT existent dans le programme : `pushing.pushall` et `info.get_version`, une fois chacune. Aucune fonction ne permet d'envoyer autre chose. Un test vérifie ces deux messages.

Le numéro de série, le code d'accès, l'adresse IP et les noms de fichiers sont masqués dans les messages enregistrés et dans le rapport. L'image reste sur le PC, hors du dépôt.

### Avec et sans le mode développeur

Le premier passage se fait dans l'état actuel de l'imprimante. Le second n'est utile qu'avant l'étape 4 : activer ce mode coupe le cloud et Bambu Handy, et peut changer le code d'accès.

### Réussite

- L'imprimante est trouvée, ou jointe par saisie manuelle.
- Le certificat est vérifié sans exception.
- Les températures correspondent à l'écran de l'imprimante.
- L'image s'ouvre et montre le plateau.

Si l'état ou l'image échoue, on s'arrête et on en parle. Un échec du FTPS n'arrête pas l'étape, mais doit être résolu avant l'étape 4.

## 7. Références lues

- [OpenBambuAPI](https://github.com/Doridian/OpenBambuAPI), licence GFDL 1.3 : MQTT, TLS, vidéo, FTP. Rien n'en sera copié dans le code.
- [bambulab-mcp-v2](https://github.com/JohnnyTheTank/bambulab-mcp-v2), licence MIT : lu pour comparer.
- [ha-bambulab](https://github.com/greghesp/ha-bambulab) et [BambuStudio](https://github.com/bambulab/BambuStudio) : lus en partie, pour `print.fun` et la plaque.
- [Wiki d'OrcaSlicer](https://www.orcaslicer.com/wiki/cli/cli_mode) : ligne de commande. Version stable vue : 2.5.5. Son empreinte officielle reste à trouver.
- [unslop](https://github.com/heydamir/unslop), licence CC BY 4.0.
