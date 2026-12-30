# Design

Syan peut changer chaque choix de cette page. Ils ont été faits sans attendre, pour livrer une version complète.

## L'idée

La seule couleur de l'interface est celle du filament monté. Une bobine verte donne des boutons verts. Buse l'assombrit ou l'éclaircit jusqu'à un contraste de 4,5 pour 1. Sans bobine, ou avec un filament transparent, l'interface est grise.

La hauteur imprimée remplace le pourcentage : la silhouette de la pièce se remplit contre une règle en millimètres.

## Police

| Proposition | Pour | Contre |
|---|---|---|
| **Hanken Grotesk** (choisie) | Chiffres nets et alignés, accents français bien dessinés, une seule famille du texte aux grands nombres | Discrète |
| Atkinson Hyperlegible Next | La plus lisible en petit, lettres impossibles à confondre | Son dessin très marqué prend le pas sur les pièces |
| Archivo | Du caractère dans les titres | Plus serrée, fatigante dans les longues listes |

Les trois sont sous licence OFL. La police est embarquée : rien n'est demandé à Internet.

## Logo

Le mot « buse » désigne la pièce par où sort le plastique, et un rapace.

| Proposition | Dessin | Avis |
|---|---|---|
| [Piqué](logo/pique.svg) | L'oiseau plonge vers une goutte | Vif, mais on lit un avion en petit |
| [**Profil**](logo/profil.svg) (choisi) | Une tête de rapace posée sur deux couches | Lisible à 16 px, et dit les deux sens |
| [Serre](logo/serre.svg) | Une buse entre deux serres | Trop de détails en petit |

## Règles

- Espacements en multiples de 4 px, peu de corps de texte, deux arrondis.
- Des lignes, pas d'ombres. Aucun dégradé décoratif, aucun emoji.
- Un état n'est jamais donné par la couleur seule : il a une icône et un mot.
- Icônes et dessins des guides faits pour Buse.
- Les animations durent 180 ms et s'arrêtent si le système demande moins de mouvement.
- Tutoiement, phrases courtes. Une erreur dit ce qui s'est passé, puis quoi faire.

## Vérifié

Captures relues en clair et en sombre, avec cinq filaments : orange, bleu, noir, blanc, transparent. Un test compare les contrastes. Un autre va de l'ouverture d'un fichier au lancement avec le clavier seul. Aucun lecteur d'écran n'a été essayé.
