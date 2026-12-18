# Mettre à jour les addons de WoW Forever

[English instructions](./README.en.md)

Un double-clic pour vérifier **les addons installés chez le joueur** et mettre à jour ceux qu’il reconnaît. Le lanceur Windows parcourt le dossier `_forever_\Interface\AddOns`, lit les fichiers de description des addons (`.toc`) et recherche leurs versions sur GitHub, CurseForge, WoWInterface ou Wago. Aucun compte GitHub ou CurseForge n’est nécessaire.

## Démarrer

1. Télécharge [WoW-Forever-Addon-Updater.exe pour Windows 10/11 x64](https://github.com/RaidenIvy/wow-forever-addon-updater/releases/latest/download/WoW-Forever-Addon-Updater.exe). Le programme est compilé en Rust et fonctionne sans installer Python ni Rust. Place le fichier dans un dossier où tu peux écrire.
2. Ferme WoW et double-clique sur le fichier. Si le jeu n’est pas détecté, sélectionne le dossier de ton installation.
3. Lis le résultat dans la fenêtre. Chaque ligne affiche le nom du dossier, la version locale et la source retenue. Appuie sur Entrée pour fermer.

L’exécutable est portable et non signé. Windows peut afficher un avertissement SmartScreen. La [page des releases](https://github.com/RaidenIvy/wow-forever-addon-updater/releases) fournit le fichier de contrôle `SHA256SUMS.txt`. Pour vérifier l’intégrité du téléchargement, compare son contenu avec le résultat de `Get-FileHash .\WoW-Forever-Addon-Updater.exe -Algorithm SHA256`.

Le lanceur cherche l’installation standard et consulte le registre Windows. En lancement interactif, s’il ne trouve pas le jeu, il propose de sélectionner le dossier et mémorise le choix sur le PC. Tu peux aussi indiquer directement le chemin dans PowerShell.

```powershell
.\WoW-Forever-Addon-Updater.exe --addons-dir "D:\Jeux\World of Warcraft\_forever_\Interface\AddOns"
```

Pour vérifier sans installer, y compris pendant que WoW tourne, utilise le mode de vérification. Il peut télécharger des archives dans un dossier temporaire pour vérifier leur compatibilité.

```powershell
.\WoW-Forever-Addon-Updater.exe --check
```

## Suivre la progression

En double-cliquant, une ligne en haut de la console indique l’étape en cours. Pendant la vérification, elle affiche le nombre de projets traités et le nom du téléchargement actif s’il y en a un. Lors d’une mise à jour, les étapes suivantes couvrent la préparation, la sauvegarde et l’installation avec contrôle des fichiers. Les résultats par addon apparaissent ensuite. En mode `--check`, seules les deux étapes de lecture et de vérification ont lieu. Dans un fichier journal, le lanceur écrit une ligne par étape.

Le fichier `.cmd` facultatif lance uniquement le fichier `.exe` placé à côté. Si tu télécharges le ZIP du code source, il indique où télécharger l’exécutable. Il ne l’installe pas et ne change pas les vérifications de sécurité de Windows.

## Langue du lanceur

Le même exécutable inclut le français, l’anglais, l’allemand et l’espagnol. Au démarrage, il parcourt les langues d’affichage préférées du compte Windows et choisit la première prise en charge. Par exemple, un compte en français canadien utilise le français. Si aucune langue ne correspond, le lanceur utilise l’anglais. La langue du client WoW et les réglages régionaux de date ou de clavier ne changent pas ce choix.

Pour choisir une langue à la main, ajoute `--lang fr`, `--lang en`, `--lang de` ou `--lang es` dans le champ Cible de ton raccourci, après le chemin de l’exécutable. L’option `--lang auto` reprend les préférences de Windows. Le joueur télécharge uniquement le fichier `.exe`. Les quatre traductions sont intégrées.

## Comment un addon est reconnu

| Source | Indice lu dans le fichier de l’addon | Publication recherchée |
| --- | --- | --- |
| GitHub | Adresse du dépôt, par exemple dans `X-GitHub`, `X-Source` ou `X-Website` | Archive jointe à la dernière publication stable. Priorité au fichier Forever lorsqu’il y a plusieurs éditions. |
| CurseForge | `X-Curse-Project-ID` ou adresse du projet | Fichier stable annoncé pour la version du client, via CFWidget. |
| WoWInterface | `X-WoWI-ID` ou adresse de la fiche | Fichier publié par le projet sur WoWInterface. |
| Wago Addons | `X-Wago-ID` | Version stable de l’édition Forever. Ce service demande une clé d’accès dans la variable d’environnement `WAGO_API_TOKEN`. |

Si plusieurs sources utilisables sont déclarées, le lanceur compare leurs versions et retient la plus récente qu’il peut confirmer. Pour une mise à jour, il vérifie notamment que l’archive contient le dossier attendu, que son manifeste est compatible avec le client Forever installé et que sa version est comparable. Les archives GitHub ambiguës et les versions illisibles sont signalées. Les modules de Blizzard sont ignorés.

**Addon sans identifiant.** Le lanceur conserve quelques correspondances connues de nom et d’auteur. Pour les autres, il consulte l’[index public d’instawow](https://github.com/layday/instawow-data/tree/data). Pour reconnaître automatiquement un projet CurseForge, il exige un seul candidat au nom de dossier exact et compare tous les fichiers `.toc`, `.lua` et `.xml` locaux avec une archive de la version déjà installée. Une correspondance incertaine laisse le dossier en place. Le jeu et les fichiers locaux ne sont pas envoyés aux services consultés.

**Associer soi-même un projet.** À côté du lanceur, crée un fichier `sources.json` avec le nom exact du dossier local et le projet choisi. Cette association est prioritaire. Voici un exemple pour deux addons réels.

```json
{
  "BugSack": "github:funkydude/BugSack",
  "Leatrix_Plus": "curse:94855"
}
```

Les autres formats acceptés sont `wowi:5995` (identifiant numérique WoWInterface de BugSack) et `wago:rkGrrgGy` (son identifiant Wago). Tu peux fournir un fichier distinct par installation avec `--sources "D:\Jeux\sources.json"`. Le fichier contient uniquement des références de projets. Garde toute clé d’accès hors de ce fichier.

## Sauvegardes et limites

GitHub peut limiter temporairement les vérifications anonymes répétées. Un projet dont aucune source ne répond apparaît comme non vérifié. Réessaie plus tard.


- Avant de remplacer les modules, le lanceur crée et vérifie une archive dans `Sauvegardes WoW Forever`, à côté du lanceur. L’option `--backup-dir` permet de choisir un autre dossier. Les réglages de personnages dans `WTF` restent en place.
- Le lanceur met à jour les projets déjà installés. Il ne propose pas de boutique d’addons. Les modules de certains packs, dont Polestar et Deadly Boss Mods, sont traités ensemble. Une dépendance obligatoire manquante peut nécessiter une installation manuelle.
- Si une publication stable est absente, si l’édition Forever manque ou si l’auteur a modifié la numérotation d’une façon non comparable, le lanceur le signale. Une source en panne n’empêche pas d’utiliser une autre source valide pour le même addon.
- Si la vérification des fichiers installés échoue, le lanceur tente de remettre les anciens modules. Après une coupure du PC, un dossier `_forever_\.mise-a-jour-addons` peut subsister. Vérifie son contenu et la dernière sauvegarde avant de relancer. Pour restaurer manuellement un module, ferme WoW, déplace son dossier actuel hors de `Interface\AddOns` et copie l’ancien dossier depuis l’archive.

Pour une transaction interrompue créée par cette version, prévisualise les opérations sans réseau ni déplacement de fichier :

```powershell
.\WoW-Forever-Addon-Updater.exe --recovery-status --addons-dir "D:\Jeux\World of Warcraft\_forever_\Interface\AddOns"
```

Après lecture du rapport JSON et une fois le jeu fermé, remplace `--recovery-status` par `--restore-interrupted` si tu veux revenir aux anciens modules. Les nouveaux fichiers non modifiés sont conservés dans un dossier de récupération distinct ; le ZIP d'origine et `WTF` ne sont pas touchés. Toute situation ambiguë (modification manuelle, ancien format sans journal, autre exécution active) est refusée. En cas d'incertitude, conserve le dossier de travail et la sauvegarde.


## Construire et tester

La version 2.0 est une application Rust native. Elle utilise `curl.exe` fourni par Windows pour les téléchargements HTTPS. L’analyse, le choix des publications, la lecture et l’écriture des archives, la sauvegarde et le retour arrière sont implémentés en Rust. Le programme utilise les fonctions de Windows pour choisir la langue, trouver le jeu et ouvrir le sélecteur de dossier.

Pour compiler depuis les sources, utilise un environnement Rust Windows x64 et le SDK Windows (outils Visual C++), ou la chaîne GNU pour Windows avec un compilateur de ressources. Depuis la racine du dépôt :

```powershell
cargo test --release --locked
.\tools\build_release.ps1
```

Le dossier `dist` reçoit le fichier `.exe`, son empreinte et les notices des bibliothèques. Le petit fichier `.cmd` est un raccourci facultatif vers l’exécutable placé à côté. Le lanceur Python historique reste accessible dans le [tag v1.1.0](https://github.com/RaidenIvy/wow-forever-addon-updater/tree/v1.1.0).

Le test facultatif `python tools/smoke_windows.py dist/WoW-Forever-Addon-Updater.exe` lance une copie de l’exécutable avec un profil temporaire, dans les quatre langues, sans Python dans son chemin de recherche. Le script `tools/compare_releases.py --help` décrit les paramètres du test comparatif. Il utilise quatre archives d’anciennes versions (BugSack, ForeverPlus, ForeverLootSparkles et Leatrix Plus) dans un dossier de test. Chaque installation de test est recréée, mise à jour par le réseau puis contrôlée octet par octet. Le dossier de jeu fourni avec `--live` est uniquement utilisé en mode de vérification.

[Comparaison mesurée avec la version Python](./docs/benchmarks/v2-windows-x64.md) · [Temps bruts](./docs/benchmarks/v2-windows-x64.csv)
