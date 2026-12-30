# Protocole de l'A1 mini

Ce que Buse suppose, et d'où ça vient. **Rien n'est confirmé sur l'A1 mini de Syan.** Le simulateur suit ce document : il ne prouve pas que la vraie machine se comporte ainsi.

## Services

| Service | Port | Usage |
|---|---|---|
| Annonces UDP | 2021 et 1990 | Trouver l'imprimante. N'importe qui peut en envoyer, donc ce n'est qu'un indice. |
| MQTT sur TLS | 8883 | État et commandes |
| FTPS implicite | 990 | Envoi du fichier |
| Images sur TLS | 6000 | Caméra |

L'utilisateur est `bblp`, le mot de passe est le code d'accès. Sur les trois services TLS, Buse vérifie la chaîne jusqu'à une racine Bambu Lab, les dates, la signature de la session, puis le nom commun, qui doit être le numéro de série. Le code ne part qu'ensuite.

## État

Buse demande `pushall` une fois par connexion, puis fusionne les messages partiels à toutes les profondeurs. Les listes sont remplacées en entier. Après 90 secondes de silence, il se reconnecte. Un champ absent reste inconnu, jamais 0.

| Champ de `print` | Sens |
|---|---|
| `gcode_state` | `IDLE`, `PREPARE`, `SLICING`, `RUNNING`, `PAUSE`, `FINISH`, `FAILED`. Toute autre valeur compte comme occupée. |
| `nozzle_temper`, `nozzle_target_temper`, `bed_temper`, `bed_target_temper` | Températures |
| `nozzle_diameter` | Buse montée |
| `layer_num`, `total_layer_num`, `mc_percent`, `mc_remaining_time` | Avancement |
| `subtask_name` | Titre de l'impression, qui sert à reconnaître celle de Buse |
| `vt_tray.tray_type`, `vt_tray.tray_color` | Bobine externe déclarée. L'imprimante ne la voit pas. |
| `lights_report` | Éclairage |
| `print_error` | Code d'erreur, écrit `0502-4007` |
| `fun` | Bit 29 à 1 : le mode développeur serait inactif |

## Commandes

Il n'existe pas de commande de G-code ni de température dans Buse.

| Action | Commande |
|---|---|
| Pause, reprise, arrêt | `print.pause`, `print.resume`, `print.stop` |
| Éclairage | `system.ledctrl` |
| Déclarer la bobine | `print.ams_filament_setting`, unité 255, emplacement 254 |
| Lancer | `print.project_file`, avec `file:///sdcard/<fichier>` et la bobine externe |

Chaque commande part une seule fois et attend sa réponse dix secondes. Sans réponse, Buse dit « non confirmé », puis lit l'état. Il ne la renvoie pas.

## Caméra

Un message de connexion de 80 octets, puis des images JPEG précédées de 16 octets qui donnent leur taille. Buse refuse au-delà de 5 Mo. La caméra n'est ouverte que lorsqu'elle est à l'écran ou quand Claude demande une image.

## À confirmer

| Point | Risque si c'est faux |
|---|---|
| L'état se lit sans mode développeur ni certificat client | Buse ne se connecte pas |
| Le bit 29 de `fun` donne le mode développeur | Le message d'aide est faux. Un refus reste reconnu à son code. |
| `url` accepte `file:///sdcard/` | Le lancement est refusé |
| Unité 255 pour la bobine externe | La bobine n'est pas déclarée, et Buse bloque le lancement |
| `subtask_name` reprend le titre envoyé | Buse ne reconnaît pas son impression |
| La numérotation de `layer_num` | La question « Ça colle ? » arrive une couche trop tôt ou trop tard |
| Le FTPS accepte une nouvelle session TLS pour les données | L'envoi échoue |
| Aucun champ ne donne la plaque posée | Aucun : Buse la fait confirmer |

Sources : [OpenBambuAPI](https://github.com/Doridian/OpenBambuAPI), [ha-bambulab](https://github.com/greghesp/ha-bambulab), [Bambu Studio](https://github.com/bambulab/BambuStudio), [bambulab-mcp-v2](https://github.com/JohnnyTheTank/bambulab-mcp-v2).
