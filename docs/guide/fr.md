# Guide

[English](en.md) · **Français** · [Español](es.md) · [TUIverse](../../README.fr.md)

Tout ce que fait TUIverse. Vous débutez ? Lisez les deux premières parties, le reste peut attendre.

- [Installer](#installer)
- [L'interface](#linterface)
- [Les gestes courants](#les-gestes-courants)
- [Ce qu'il promet](#ce-quil-promet)
- [Un catalogue vivant](#un-catalogue-vivant)
- [Commandes](#commandes)
- [Gestionnaires de paquets](#gestionnaires-de-paquets)
- [Profils de lancement](#profils-de-lancement)
- [Changer de machine](#changer-de-machine)
- [Apparence et touches](#apparence-et-touches)
- [Fichiers](#fichiers)
- [En cas de problème](#en-cas-de-problème)
- [Limites](#limites)
- [Licence](#licence)

## Installer

Téléchargez le fichier de votre système depuis la [dernière version](https://github.com/Pierre747/tuiverse/releases/latest), ouvrez un terminal dans son dossier et lancez la commande. Sur ARM64, remplacez `x86_64` par `aarch64` ; il n'y a pas de paquet Arch tout prêt pour ARM, prenez l'AppImage.

| Système | Commande |
|---|---|
| Arch, CachyOS, Manjaro, EndeavourOS | `sudo pacman -U ./tuiverse-x86_64.pkg.tar.zst` |
| Debian, Ubuntu, Mint, Pop!_OS | `sudo apt install ./tuiverse-x86_64.deb` |
| Fedora, AlmaLinux, Rocky | `sudo dnf install ./tuiverse-x86_64.rpm` |
| openSUSE | `sudo zypper install --allow-unsigned-rpm ./tuiverse-x86_64.rpm` |

Les paquets ajoutent TUIverse au menu de votre bureau. Ils ne sont pas signés, ce que certains gestionnaires signalent. Pour le mettre à jour, voir [Mettre à jour TUIverse](#mettre-à-jour-tuiverse).

### AppImage

Un seul fichier, qui marche sur tout Linux sans rien installer. Autorisez son exécution, dans les propriétés du fichier ou avec cette commande, puis double-cliquez dessus :

```bash
chmod +x tuiverse-x86_64.AppImage
```

TUIverse s'ouvre dans une fenêtre de terminal et propose de s'ajouter au menu de vos applications. Il se copie alors dans `~/.local/bin` : vous pouvez supprimer le fichier téléchargé. `tuiverse menu --remove` annule tout.

Elle utilise FUSE, présent sur la plupart des systèmes. Si elle indique qu'elle ne peut pas se monter, cette option la décompresse le temps de l'exécution :

```bash
./tuiverse-x86_64.AppImage --appimage-extract-and-run
```

### Archive

`tuiverse-…-x86_64-linux.tar.gz` contient le programme seul. Il est statique : décompressez, puis placez `tuiverse` où vous voulez. Il a déjà le droit de s'exécuter : décompressez, puis double-cliquez sur `tuiverse`, comme pour l'AppImage.

### Vérifier un téléchargement

Prenez `SHA256SUMS` dans la même version, puis :

```bash
sha256sum --check --ignore-missing SHA256SUMS
```

### Compiler soi-même

Avec Rust 1.88 ou plus récent :

```bash
git clone https://github.com/Pierre747/tuiverse
```

```bash
cargo install --path tuiverse/crates/tuiverse --locked
```

Au premier lancement sur un bureau, TUIverse propose de s'ajouter au menu de vos applications, avec son icône. `tuiverse menu` fait la même chose à tout moment.

### Mettre à jour TUIverse

Dans l'onglet `Updates`, `v` cherche aussi une version plus récente de TUIverse. Elle apparaît alors en tête de liste : Entrée montre ce qui va se passer, `y` accepte. TUIverse télécharge le fichier sur GitHub, vérifie sa somme de contrôle publiée, puis redémarre. Une AppImage ou une archive est remplacée sur place, sans mot de passe. Un paquet est installé par votre gestionnaire de paquets. Dans un terminal : `tuiverse upgrade tuiverse`.

Compilé avec Cargo, ou installé par le paquet de quelqu'un d'autre ? Mettez-le à jour comme vous l'avez installé.

**Deux copies.** Une AppImage essayée d'abord, puis un paquet : l'ancienne copie peut s'ouvrir à la place de la nouvelle. Depuis la version 1.1.4, TUIverse le signale à l'ouverture, montre où sont les deux, et `y` supprime l'ancienne. Vos favoris, vos notes et vos réglages restent. Il ne supprime que son propre fichier, dans votre dossier personnel, et seulement si aucun gestionnaire de paquets ne l'a installé. Sinon, il vous dit quoi désinstaller. Pour voir les copies vous-même : `type -a tuiverse`.

### Désinstaller TUIverse

| Installé avec | Commande |
|---|---|
| Arch | `sudo pacman -R tuiverse-bin` |
| Debian, Ubuntu | `sudo apt remove tuiverse` |
| Fedora | `sudo dnf remove tuiverse` |
| openSUSE | `sudo zypper remove tuiverse` |
| AppImage | supprimez le fichier |

Vos réglages restent dans les répertoires indiqués dans [Fichiers](#fichiers).

## L'interface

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
| `o` | Choisir ce que montre le premier onglet : favoris, ouvertes récemment, masquées, tous les programmes |
| `s` | Changer le tri |
| `a` | Ouvrir avec des arguments, dans un autre répertoire ou une autre copie |
| `f` `x` `c` | Favori, masquer, corriger le type. `c` puis `TUI` ajoute un programme à vos applications |
| `n` `t` | Écrire une note, choisir des collections. `/#nom` retrouve une collection |
| `p` | Demander au projet lui-même sa dernière version |
| `D` | Tableau de bord |
| `r` | Rechercher à nouveau les applications installées |
| `?` `q` | Aide, quitter |

## Les gestes courants

**Voir ce qui est installé.** Ouvrez TUIverse : c'est le premier onglet.

**Installer une application.** Onglet `Catalog`, ou `/` et quelques mots. Entrée montre la commande ; `y` l'accepte.

**Installer ce que le catalogue n'a pas.** `/`, tapez son nom, puis choisissez « Not here? Press Enter to search your package managers online ».

**Désinstaller.** Choisissez l'application, puis `d` ou le bouton rouge. `Tab` dans la fenêtre retire aussi les dépendances devenues inutiles. Vos fichiers personnels restent.

**Mettre à jour.** Onglet `Updates`, `v` pour vérifier, puis `u` pour une application ou `U` pour tout.

**Masquer ce qui ne vous intéresse pas.** `x`. Pour le retrouver : `o`, puis Hidden, puis de nouveau `x`.

## Ce qu'il promet

- **Aucun programme n'est exécuté pour savoir ce qu'il est.** Les fichiers sont seulement lus. Seul ce que vous lancez s'exécute, directement et sans shell.
- **Chaque verdict est expliqué** : `tuiverse info <app>` montre les preuves, `tuiverse classify` corrige.
- **L'inconnu reste inconnu.** Une version ou un dépôt manquant n'est jamais inventé.
- **Pas de réseau sans demande.** Chercher dans les dépôts, vérifier les mises à jour et installer passent par vos gestionnaires de paquets. L'AUR, crates.io, npm, le relais de Go et PyPI reçoivent alors les mots cherchés, ou les noms de ce que vous en avez installé. `disabled_managers` permet d'en écarter. Vérifier les mises à jour lit aussi la dernière version de TUIverse sur GitHub. `p` interroge le dépôt git du projet choisi. Le catalogue n'est téléchargé que si vous l'avez accepté : une fois par jour, depuis GitHub, le même fichier pour tout le monde. Il contient des descriptions et des noms de paquets, jamais une commande. Pour changer d'avis, appuyez sur `r` dans le catalogue, ou écrivez `catalog_updates = true` ou `false` dans `config.toml`. `tuiverse catalog --refresh` le télécharge aussitôt. Rien d'autre ne quitte votre machine.
- **Rien ne change sans confirmation.** Chaque opération montre d'abord la commande exacte et les paquets touchés. Le gestionnaire pose ensuite ses propres questions, dans votre terminal, et `sudo` y demande le mot de passe. TUIverse ne le voit jamais.
- **Jamais de mise à jour partielle sous Arch.** Si des mises à jour attendent, installer un paquet met tout le système à jour, et l'annonce.

## Un catalogue vivant

Chaque semaine :

- **Nous cherchons de nouvelles applications terminal** : sur GitHub, dans des listes publiques comme [awesome-ratatui](https://github.com/ratatui/awesome-ratatui) et [Terminal Trove](https://terminaltrove.com/), et parmi celles [proposées par leurs développeurs](https://github.com/Pierre747/tuiverse/issues/new?template=application.yml).
- **Nous vérifions chacune avant de l'ajouter** : une vraie interface plein écran, un code libre, une version publiée, et un paquet qu'un gestionnaire connu de TUIverse peut installer. Rien n'est ajouté au hasard, ni sans l'accord du projet.
- **Nous contrôlons celles qui y sont déjà** : le projet est-il toujours actif, ses paquets existent-ils encore ? Les projets abandonnés ne sont plus proposés. Si vous en avez un, il reste installé et TUIverse le reconnaît toujours.

Tout cela se passe de notre côté. TUIverse ne fouille pas le web depuis votre machine : il télécharge le résultat une fois par jour, si vous l'avez accepté.

## Commandes

Chaque commande marche sans l'interface, dans un script ou par habitude. `tuiverse <commande> --help` en explique une.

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
| `upgrade [application]` | Mettre à jour tout le système, ou une application. `--no-aur` laisse l'AUR de côté, `--manager flatpak` met à jour ce qui vient de Flatpak. `tuiverse` met à jour TUIverse lui-même |
| `remove <application>` | Supprimer. `--unneeded` retire aussi les dépendances devenues inutiles |
| `log` | Opérations faites avec TUIverse |
| `upstream <application>` | Dernière version publiée par le projet, lue dans ses étiquettes git |
| `draft <commande>`, `check-entry <fichier>` | Pour [contribuer au catalogue](../../crates/core/catalog/README.fr.md) |
| `scan` | Résumé. `--full` ignore les analyses en cache |
| `list` | Applications vérifiées. `--all` inclut tous les programmes |
| `info <app>` | Preuves, paquets, copies, liens |
| `doctor` | Gestionnaires, répertoires, problèmes |
| `menu` | Ajouter TUIverse au menu des applications, avec son icône, si aucun paquet ne l'a fait. `--remove` l'en retire |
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
- Avec `pipx` et `uv`, l'application terminal est parfois une partie facultative de son paquet. TUIverse la demande : `qbit-ops[tui]`. Installée sans elle, l'application ne s'ouvre pas : désinstallez-la, puis réinstallez-la depuis TUIverse.
- Une version que vous avez fixée, un paquet retenu, ou un programme venu d'un dépôt git ou d'un répertoire, est laissé tel quel.

## Profils de lancement

Certaines applications ne s'ouvrent qu'avec un mot de plus, comme `qbit-ops tui`. Pour celles du catalogue, TUIverse l'ajoute.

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

## Fichiers

| Emplacement | Contenu |
|---|---|
| `~/.config/tuiverse/config.toml` | `extra_paths = ["/opt/outils"]`, [apparence et touches](#apparence-et-touches), `standard_paths = false` pour s'en tenir au `PATH`, `aur_helper = "yay"` (ou `"paru"`, `"none"`), `disabled_managers = ["npm"]`, `catalog_updates = false` |
| `~/.local/share/tuiverse/library.toml` | Vos favoris, corrections, notes, collections et profils. Le seul fichier à sauvegarder |
| `~/.local/state/tuiverse/history.jsonl` | Applications lancées et dates, sans les arguments |
| `~/.local/state/tuiverse/operations.jsonl` | Journal des installations, mises à jour et suppressions |
| `~/.cache/tuiverse/` | Peut être supprimé à tout moment |

## En cas de problème

**Il manque une application.** `tuiverse doctor` montre les répertoires parcourus et les problèmes trouvés. Ajoutez un programme avec `tuiverse add <chemin>`, ou un répertoire avec `extra_paths`. TUIverse ne liste que les applications terminal dont il est sûr : celles de son catalogue, et celles que vous confirmez. Les autres sont dans le menu `o`, sous « Every program » : là, `c` puis `TUI` en ajoute une à vos applications.

**La liste contient autre chose qu'une application terminal.** `x` la masque, `c` corrige son type.

**Les couleurs sont pauvres.** Votre terminal n'annonce que 256 couleurs. S'il en gère davantage, démarrez-le avec `COLORTERM=truecolor`.

**Pas d'animations.** Elles sont désactivées par SSH et s'arrêtent après une minute sans touche. `animations = true` les active aussi par SSH.

**Impossible de sélectionner du texte.** Gardez Maj enfoncée, ou réglez `mouse = false`.

**Des mises à jour semblent manquer sous Arch.** Installez `pacman-contrib`.

**Autre chose ?** [Dites-le nous](https://github.com/Pierre747/tuiverse/issues), avec ce qu'affiche `tuiverse doctor`. Relisez-le d'abord : il contient des noms de répertoires.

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
- La détection n'est pas exhaustive. L'analyse statique dit qu'un programme *peut* occuper l'écran, ce qui est aussi vrai de certaines commandes. L'[étude](../01-etude.md) donne des chiffres.

## Licence

Code : MIT ou Apache-2.0, au choix. Catalogue : CC0.
