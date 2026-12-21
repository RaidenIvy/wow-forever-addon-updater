# Performances sur Windows x64

Mesures du 10 décembre 2026 sur un Intel Core i5-10600K, Windows 11 build 26300. Le point de référence est l’exécutable Python publié en version 1.1.0. Les deux séries utilisent le lanceur Rust complet. La deuxième porte sur le fichier de la release, vérifié par son empreinte SHA-256 `d2d8db760b4daef3bb763708700e8a6b9d0c71c231d4e771fa407b1d88838369`.

Cette empreinte identifie le binaire historique mesuré, pas un téléchargement actuel. Pour vérifier un téléchargement, utilise le fichier SHA256SUMS.txt de sa propre publication.

| Sources utilisées pour les mises à jour | Opération | Essais par exécutable | Médiane Python | Médiane Rust | Rapport |
|---|---|---:|---:|---:|---:|
| GitHub + CurseForge | Démarrage et fermeture avec `--version` | 12 | 0.685 s | 0.014 s | 50.51× |
| GitHub + CurseForge | Vérification en ligne sans installation | 6 | 1.425 s | 0.619 s | 2.30× |
| GitHub + CurseForge | Mise à jour des quatre addons | 4 | 3.015 s | 1.090 s | 2.77× |
| WoWInterface + CurseForge | Démarrage et fermeture avec `--version` | 12 | 0.694 s | 0.014 s | 51.40× |
| WoWInterface + CurseForge | Vérification en ligne sans installation | 6 | 1.293 s | 0.531 s | 2.43× |
| WoWInterface + CurseForge | Mise à jour des quatre addons | 4 | 3.155 s | 1.199 s | 2.63× |

Chaque mesure démarre un nouveau processus et s’arrête quand il se termine. L’ordre est alterné. Pour l’installation, chaque essai repart des mêmes archives déjà installées dans un nouveau dossier de jeu isolé. Le chronomètre inclut les requêtes réseau, le téléchargement, la sauvegarde, l’installation et la vérification des fichiers. La préparation du jeu de données et les vérifications indépendantes du banc de test sont hors chronométrage. Les débits, la disponibilité des services et leurs caches peuvent faire varier ces résultats sur un autre PC ou à un autre moment.

La première vérification en ligne utilise 17 projets installés (47 dossiers). La deuxième utilise quatre projets et WoWInterface comme source explicite de BugSack. Une répétition de la première série a atteint le quota GitHub anonyme. Cette série incomplète est exclue des médianes. La deuxième vérifie les téléchargements de WoWInterface et CurseForge avec le binaire distribué.

### Mises à jour réellement installées

| Projet | Ancienne version | Nouvelle version |
|---|---|---|
| BugSack | 12.1.9 | 12.1.10 |
| ForeverLootSparkles | 2.1.0 | 2.2.0 |
| ForeverPlus | 1.1.12 | 1.1.13 |
| Leatrix Plus | 1.60.40 | 1.60.41 |

À chaque essai, le test vérifie les fichiers installés entre les deux implémentations, le contenu de la sauvegarde par rapport à l’arborescence initiale et l’intégrité d’un fichier témoin de réglages sous `WTF`. Un second passage confirme que les quatre projets sont à jour. La vérification de Wago utilise une réponse simulée de son service ; aucune clé personnelle n’a servi au test.

Les [mesures brutes](./v2-windows-x64.csv) et le [script de comparaison](../../tools/compare_releases.py) sont fournis. Le fichier Rust pèse 2 693 632 octets, contre 9 620 247 pour la version Python. Le temps de démarrage correspond à `--version` et inclut la fermeture du processus.
