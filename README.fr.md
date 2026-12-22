# TUIverse

Trouve et lance les applications terminal installées sur votre machine, et indique d'où elles viennent.

[English version](README.md)

![Applications installées et fiche de celle choisie](docs/interface.png)

**État : version 1.0, testée en conteneur mais encore peu sur de vraies machines.** TUIverse détecte, explique, lance, installe, met à jour et supprime, avec les [gestionnaires de paquets](#gestionnaires-de-paquets) d'Arch, Debian, Ubuntu et Fedora, et ceux des langages de programmation. Voir la [feuille de route](docs/02-conception.md#9-feuille-de-route).

## Interface

Le programme est en anglais. `tuiverse` ouvre l'interface, qui a trois onglets :

- **Installed** : vos applications terminal, marquées `● Installed` en vert.
- **Catalog** : les applications que vous pouvez installer.
- **Updates** : celles qui ont une version plus récente.

Tapez `/`, quelques lettres, puis Entrée pour ouvrir une application. La recherche couvre ce qui est installé, puis le catalogue, et propose d'interroger vos gestionnaires de paquets en ligne. En quittant une application, vous revenez à la liste.

Ce que vous pouvez faire de l'application choisie est toujours affiché sous forme de boutons : ouvrir, mettre à jour, désinstaller, installer. Ils marchent au clavier et à la souris. Dans la plupart des terminaux, gardez Maj enfoncée pour sélectionner du texte.

| Touche | Action |
|---|---|
| Entrée | Ouvrir, ou installer ce qui n'est pas encore là |
| `/` | Rechercher |
| `d`, Suppr | Désinstaller |
| `i` | Installer |
| `u` | Mettre à jour cette application. Si elle vient des dépôts d'Arch : tout le système, comme Arch l'exige |
| `U` | Tout mettre à jour |
| `v` | Vérifier les mises à jour |
| flèches, `j` `k`, `g` `G` | Se déplacer |
| ← →, Tab, `1` `2` `3` | Changer d'onglet |
| `l` `h` | Lire la fiche, revenir à la liste |
| `o` | Choisir ce que montre le premier onglet : favoris, ouvertes récemment, hors catalogue, masquées, tous les programmes |
| `s` | Changer le tri |
| `a` | Ouvrir avec des arguments, dans un autre répertoire ou une autre copie |
| `f` `x` `c` | Favori, masquer, corriger le type |
| `n` `t` | Écrire une note, choisir des collections. `/#nom` retrouve une collection |
| `p` | Demander au projet lui-même sa dernière version |
| `D` | Tableau de bord |
| `r` | Rechercher à nouveau les applications installées |
| `?` `q` | Aide, quitter |

## Principes

- **Aucun programme n'est exécuté pour savoir ce qu'il est.** Les fichiers sont seulement lus. Seul ce que vous lancez s'exécute, directement et sans shell.
- **Chaque verdict est expliqué** : `tuiverse info <app>` montre les preuves, `tuiverse classify` corrige.
- **L'inconnu reste inconnu.** Une version ou un dépôt manquant n'est jamais inventé.
- **Pas de réseau sans demande.** Chercher dans les dépôts, vérifier les mises à jour et installer passent par vos gestionnaires de paquets. L'AUR, crates.io, npm, le relais de Go et PyPI reçoivent alors les mots cherchés, ou les noms de ce que vous en avez installé. `disabled_managers` permet d'en écarter. `p` interroge le dépôt git du projet choisi. Rien d'autre ne quitte votre machine.
- **Rien ne change sans confirmation.** Chaque opération montre d'abord la commande exacte et les paquets touchés. Le gestionnaire pose ensuite ses propres questions, dans votre terminal, et `sudo` y demande le mot de passe. TUIverse ne le voit jamais.
- **Jamais de mise à jour partielle sous Arch.** Si des mises à jour attendent, installer un paquet met tout le système à jour, et l'annonce.

## Commandes

| Commande | Rôle |
|---|---|
| `launch <app> [arguments]` | Lancer sans ouvrir l'interface. `--profile <nom>` utilise un profil |
| `export`, `import <fichier>` | Retrouver ses applications sur une autre machine |
| `note <app> [texte]` | Afficher ou écrire une note |
| `tag`, `untag <app> <collection>` | Ranger dans une collection, montrée par `list --collection` |
| `catalog [mots]` | Applications du catalogue, installées ou non |
| `search <mots>` | Chercher dans tout ce qu'offrent vos gestionnaires |
| `updates` | Vérifier les mises à jour. `--all` inclut tous les paquets |
| `install <paquet>` | Installer. `dépôt/nom` impose le dépôt, `aur/nom` l'AUR, `cargo:nom` un autre gestionnaire |
| `upgrade [application]` | Mettre à jour tout le système, ou une application. `--no-aur` laisse l'AUR de côté, `--manager flatpak` met à jour ce qui vient de Flatpak |
| `remove <application>` | Supprimer. `--unneeded` retire aussi les dépendances devenues inutiles |
| `log` | Opérations faites avec TUIverse |
| `upstream <application>` | Dernière version publiée par le projet, lue dans ses étiquettes git |
| `draft <commande>`, `check-entry <fichier>` | Pour [contribuer au catalogue](crates/core/catalog/README.fr.md) |
| `scan` | Résumé. `--full` ignore les analyses en cache |
| `list` | Applications détectées. `--all` inclut tous les programmes |
| `info <app>` | Preuves, paquets, copies, liens |
| `doctor` | Gestionnaires, répertoires, problèmes |
| `classify <app> <type>` | Corriger un verdict |
| `favorite`, `unfavorite`, `hide`, `unhide`, `add <chemin>` | Ajuster la liste |

`scan`, `list`, `info`, `search`, `updates` et `doctor` acceptent `--json`.

`install`, `upgrade`, `remove` et `import` acceptent `--dry-run`, qui montre le plan sans rien faire.

## Gestionnaires de paquets

Celui du système répond en premier. Pour un autre, donnez son nom : `tuiverse install npm:gtop`.

| Gestionnaire | Lit et supprime | Recherche | Met à jour un paquet | Met tout à jour |
|---|---|---|---|---|
| `pacman`, avec Paru ou Yay | oui | oui | AUR seulement | oui |
| `apt` | oui | oui | oui | oui |
| `dnf` 4 et 5 | oui | oui | oui | oui |
| `flatpak` | oui | oui | oui | oui |
| `brew`, formules seulement | oui | oui | oui | oui |
| `cargo` | oui | oui | oui | non |
| `npm`, paquets globaux | oui | oui | oui | non |
| `pipx`, `uv` | oui | non : PyPI n'en offre pas | oui | oui |
| `go` | oui | non : Go n'en offre pas | oui | non |

- **N'importe qui peut publier** sur crates.io, PyPI, npm ou comme module Go, et l'installation peut exécuter du code de l'auteur. TUIverse le rappelle à chaque fois. Les applications du catalogue portent la mention `TUI` : leurs noms de paquets ont été vérifiés.
- Ce dont un programme a besoin reste en place : si une suppression en entraînait d'autres, TUIverse la refuse.
- npm n'installe jamais dans un répertoire du système. Homebrew ne tourne jamais en root.
- Go ne sait pas désinstaller : TUIverse montre puis exécute `rm` sur le programme lui-même.
- Une version que vous avez fixée, un paquet retenu, ou un programme venu d'un dépôt git ou d'un répertoire, est laissé tel quel.

## Profils de lancement

`a` ouvre un formulaire : programme, arguments, répertoire et variables (`NOM=valeur`, séparées par des espaces). Donnez-lui un nom, puis Ctrl-S l'enregistre. Il se choisit ensuite sur la première ligne, ou avec `launch --profile`.

Un profil peut contenir un secret. Il est stocké en clair dans `library.toml`, lisible par vous seul, et son contenu n'apparaît ni dans les journaux ni dans les exports.

## Changer de machine

```bash
tuiverse export > applications.toml
```

`--collection <nom>` ou `--favorites` limite la liste, `--notes` y joint vos notes. Sur l'autre machine :

```bash
tuiverse import applications.toml
```

Ce qui manque est installé après confirmation, par un autre gestionnaire si le catalogue en connaît un sur place. Vos favoris et collections s'ajoutent à ceux qui existent.

## Apparence et touches

Dans `~/.config/tuiverse/config.toml` :

```toml
colors = "light"      # dark, light, contrast, terminal, none
icons = "unicode"     # none, unicode, nerd (police Nerd Fonts requise)
animations = false    # par défaut : oui, sauf par SSH
mouse = false         # par défaut : oui

[theme]               # facultatif : nom, numéro de 0 à 255 ou #rrggbb
accent = "#ff79c6"

[keys]                # facultatif : une touche par commande
remove = "X"
```

- Couleurs : `text`, `background`, `accent`, `dim`, `good`, `warn`, `danger`, `selected-text`, `selected-background`.
- Les animations s'arrêtent après une minute sans touche, et quand la fenêtre perd le focus.
- Les couleurs exactes demandent un terminal qui les annonce (`COLORTERM=truecolor`). Les autres reçoivent la plus proche parmi 256, sans les lueurs derrière le titre.
- Commandes : `quit`, `help`, `search`, `down`, `up`, `first`, `last`, `details`, `list`, `view`, `sort`, `scan`, `check`, `install`, `upgrade`, `upgrade-all`, `upstream`, `remove`, `favorite`, `hide`, `classify`, `launch-with`, `note`, `collections`, `dashboard`.

## Limites

- Les opérations quittent l'interface le temps de s'exécuter. C'est voulu : dans un panneau intégré, votre mot de passe passerait par TUIverse.
- Pas de logos graphiques, seulement un symbole par catégorie.

- La dernière version d'un projet demande `git`. Elle reste « unknown » si ses étiquettes ne suivent pas une numérotation claire, ou si le catalogue ne connaît pas son dépôt.
- Les dépendances d'un paquet AUR ne figurent pas dans l'aperçu : c'est Paru ou Yay qui les affiche.
- Un paquet en conflit avec un autre, comme `gvim` avec `vim`, est refusé dès l'aperçu. Installez-le avec `pacman`, qui propose le remplacement.
- Vérifier les dépôts demande `pacman-contrib` (`checkupdates`). Sans lui, TUIverse signale que des mises à jour peuvent manquer.
- L'AUR demande Paru ou Yay, installé dans `/usr/bin`. **Aucun des deux n'a encore été testé pour de vrai** : le format de leurs réponses vient de leur code source.
- Un paquet `-git` reste « unknown » si l'AUR n'annonce rien de plus récent.
- DNF ne simule qu'en root : l'aperçu montre ce que vous avez demandé, et DNF affiche lui-même le reste avant de poser sa question.
- Avec `dnf` et `flatpak`, les paquets retenus par leurs propres réglages ne sont pas signalés.
- `--unneeded` ne vaut que pour `pacman`, `apt` et `dnf`.
- Homebrew doit vous appartenir, ou appartenir à root. Les casks ne sont pas gérés.
- Cargo garde les fonctionnalités choisies (« features »), pas les autres options comme `--git`.
- Zypper, apk, XBPS, Portage, Nix et Snap ne sont pas gérés. Les programmes y sont trouvés, mais sans version ni origine.
- La détection n'est pas exhaustive. L'analyse statique dit qu'un programme *peut* occuper l'écran, ce qui est aussi vrai de certaines commandes. L'[étude](docs/01-etude.md) donne des chiffres.

## Installation

Chaque [version publiée](https://github.com/Pierre747/tuiverse/releases) propose des fichiers pour x86-64 et ARM64 (`aarch64`), avec leurs sommes de contrôle dans `SHA256SUMS`.

| Système | Commande, dans le répertoire du fichier |
|---|---|
| Debian, Ubuntu | `sudo apt install ./tuiverse_1.0.0-1_amd64.deb` |
| Fedora, AlmaLinux | `sudo dnf install ./tuiverse-1.0.0-1.x86_64.rpm` |
| Tout Linux | Décompresser `tuiverse-1.0.0-x86_64-linux.tar.gz` et placer `tuiverse` dans le `PATH` |

Le programme est statique : il n'a besoin d'aucune bibliothèque. Les paquets ne sont pas signés, ce que `dnf` signale.

## Compilation

```bash
cargo build --release
```

Rust 1.88 ou plus récent. Pour un binaire entièrement statique, ajoutez `--target x86_64-unknown-linux-musl`.

## Fichiers

| Emplacement | Contenu |
|---|---|
| `~/.config/tuiverse/config.toml` | `extra_paths = ["/opt/outils"]`, `language = "fr"`, [apparence et touches](#apparence-et-touches), `standard_paths = false` pour s'en tenir au `PATH`, `aur_helper = "yay"` (ou `"paru"`, `"none"`), `disabled_managers = ["npm"]` |
| `~/.local/share/tuiverse/library.toml` | Vos favoris, corrections, notes, collections et profils. Le seul fichier à sauvegarder |
| `~/.local/state/tuiverse/history.jsonl` | Applications lancées et dates, sans les arguments |
| `~/.local/state/tuiverse/operations.jsonl` | Journal des installations, mises à jour et suppressions |
| `~/.cache/tuiverse/` | Peut être supprimé à tout moment |

## Licence

Code : MIT ou Apache-2.0, au choix. Catalogue : CC0.
