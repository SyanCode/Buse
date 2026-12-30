# Performance

Mesures du 30 décembre 2026, toutes sur l'imprimante simulée. Les machines de mesure n'ont pas de carte graphique : le processeur dessine tout.

| Objectif | Windows, version installée | Linux | Résultat |
|---|---|---|---|
| Démarrage sous 1,5 s | 0,58 à 0,83 s ; **7,4 à 8,1 s au premier lancement** | 0,9 à 1,2 s | Tenu, sauf le tout premier lancement |
| Moins de 250 Mo au repos | 67 à 71 Mo ; 97 à 101 Mo avec le plateau en 3D | 368 à 566 Mo | Tenu sous Windows, **manqué sous Linux** |
| Moins de 1 % du processeur au repos | 0 à 0,06 % ; 0,02 à 0,08 % avec le plateau | 0,4 % ; 1,5 % d'un cœur avec le simulateur | Tenu sous Windows |
| État affiché en moins de 300 ms | 28, 117, 132 et **302 ms** quand tout l'écran change, 8 à 22 ms pour une ligne | 147 ms quand tout l'écran change, 9 à 13 ms pour une ligne | Tenu en général, dépassé de 2 ms une fois |
| Un million de triangles à 60 images par seconde | 6 à 9 images par seconde | 13 à 27 images par seconde | **Non vérifié** : il faut une vraie carte graphique |

Un modèle d'un million de triangles s'ouvre en 1 à 1,7 s sous Linux, 1,4 à 4,1 s sous Windows.

## Méthode

**Windows.** `tools/measure.ps1` tourne dans l'intégration continue, sur Windows Server avec quatre processeurs. Il installe Buse, le lance cinq fois et attend que le premier bouton existe pour le système. La mémoire est la part privée de `buse.exe` et de tous les processus WebView2 qu'il a lancés. Le processeur est mesuré pendant 20 secondes, en part de la machine entière. Les résultats sont dans l'élément `measures-windows` de chaque exécution.

**Linux.** La même application, construite en version finale, dans un conteneur de quatre processeurs. Le moteur web WebKit y prend l'essentiel de la mémoire. Buse seul occupe environ 106 Mo avec le simulateur.

**Délai d'affichage et gros modèle.** `apps/desktop/e2e/performance.spec.ts`, dans Chromium. Le délai va de l'envoi par l'imprimante simulée à l'image dessinée. Le test fait sept relevés et échoue si la valeur médiane dépasse 300 ms. Le premier relevé, le plus lourd, est affiché mais ne fait pas échouer le test à lui seul. L'application regroupe les changements toutes les 100 ms, ce que le test imite. Le réseau Wi-Fi s'ajoutera sur la vraie machine.

## À refaire sur le PC de Syan

- Le million de triangles, avec la carte graphique.
- Le premier lancement. Ces 7 à 8 s viennent sans doute de la préparation de WebView2 par Windows, ce qui n'est pas confirmé.
- Le délai d'affichage avec l'A1 mini.
