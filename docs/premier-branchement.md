# Premier branchement à l'A1 mini

Rien ici n'a encore été fait. Suis l'ordre : chaque étape confirme ce dont la suivante a besoin.

## 1. Lire, sans rien changer

Lance [la sonde de l'étape 0](etape-0.md). Elle ne peut ni imprimer, ni chauffer, ni bouger. Si l'état ou l'image échoue, arrête-toi là.

## 2. Suivre dans Buse

Installe Buse et connecte l'imprimante sans changer son mode.

- Les températures et la couche sont celles de l'écran de l'imprimante.
- L'image de la caméra change.
- Débranche le réseau un instant : Buse doit dire que l'état est ancien, puis se reconnecter.

## 3. Comparer une découpe

Découpe la même pièce dans Buse et dans OrcaSlicer 2.5.5, avec les profils A1 mini, 0,20 mm. Le temps, le poids et les températures doivent être proches.

## 4. Activer le mode développeur

Il coupe le cloud et l'application mobile, et le code d'accès peut changer. Relance la sonde après. Dans Buse, teste d'abord l'éclairage : c'est la commande qui risque le moins.

## 5. Imprimer une pièce d'un gramme

Reste devant la machine, la main près de son bouton d'arrêt. Plateau vide, plaque propre.

1. Déclare la bobine depuis la liste, et regarde ce que l'écran de l'imprimante affiche.
2. Lance la pièce.
3. Essaie la pause, la reprise, puis l'arrêt.

Si l'imprimante refuse, note le code affiché. Buse n'envoie jamais deux fois un lancement.

## Ce que ces essais doivent trancher

La liste est dans [protocol.md](protocol.md), section « À confirmer ».
