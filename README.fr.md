# TUIverse

Trouve et lance les applications terminal installées sur votre machine, et indique d'où elles viennent.

[English version](README.md)

![Liste des applications et fiche détaillée](docs/interface.png)

**État : version 0.4, à essayer avec prudence.** TUIverse détecte, explique, lance, installe, met à jour et supprime, sous Arch Linux et CachyOS. Voir la [feuille de route](docs/02-conception.md#9-feuille-de-route).

## Interface

`tuiverse` ouvre l'interface. Tapez `/`, quelques lettres, puis Entrée pour lancer une application. En la quittant, vous revenez à la liste.

| Touche | Action |
|---|---|
| Entrée | Lancer |
| `a` | Lancer avec des arguments, dans un autre répertoire ou une autre copie |
| `/` | Rechercher : nom, commande, paquet, description, catégorie |
| `j` `k`, flèches, `g` `G` | Se déplacer |
| `l` `h` | Fiche, liste |
| Tab | Vue suivante : favoris, mises à jour, catalogue, dépôts, récentes, hors catalogue, masquées, tous les programmes |
| `s` | Changer le tri |
| `f` `x` `c` | Favori, masquer, corriger le type |
| `n` `t` | Écrire une note, choisir des collections. `/#nom` retrouve une collection |
| `D` | Tableau de bord |
| `r` | Relancer l'analyse |
| `v` | Vérifier les mises à jour |
| `i` | Installer, depuis les vues Catalogue et Dépôts. Sur un paquet AUR à mettre à jour : le mettre à jour |
| `u` | Mettre à jour tout le système |
| `d` | Supprimer |
| `U` | Demander au projet lui-même sa dernière version |
| `?` `q` | Aide, quitter |

## Principes

- **Aucun programme n'est exécuté pour savoir ce qu'il est.** Les fichiers sont seulement lus. Seul ce que vous lancez s'exécute, directement et sans shell.
- **Chaque verdict est expliqué** : `tuiverse info <app>` montre les preuves, `tuiverse classify` corrige.
- **L'inconnu reste inconnu.** Une version ou un dépôt manquant n'est jamais inventé.
- **Pas de réseau sans demande.** Chercher dans les dépôts, vérifier les mises à jour et installer passent par pacman, Paru ou Yay. L'AUR reçoit alors les mots cherchés, ou les noms de vos paquets hors dépôts. `U` interroge le dépôt git du projet choisi. Rien d'autre ne quitte votre machine.
- **Rien ne change sans confirmation.** Chaque opération montre d'abord la commande exacte et les paquets touchés. pacman, Paru ou Yay posent ensuite leurs propres questions, dans votre terminal, et `sudo` y demande le mot de passe. TUIverse ne le voit jamais.
- **Jamais de mise à jour partielle.** Si des mises à jour attendent, installer un paquet met tout le système à jour, et l'annonce.

## Commandes

| Commande | Rôle |
|---|---|
| `launch <app> [arguments]` | Lancer sans ouvrir l'interface. `--profile <nom>` utilise un profil |
| `export`, `import <fichier>` | Retrouver ses applications sur une autre machine |
| `note <app> [texte]` | Afficher ou écrire une note |
| `tag`, `untag <app> <collection>` | Ranger dans une collection, montrée par `list --collection` |
| `catalog [mots]` | Applications du catalogue, installées ou non |
| `search <mots>` | Chercher dans les dépôts et l'AUR |
| `updates` | Vérifier les mises à jour. `--all` inclut tous les paquets |
| `install <paquet>` | Installer. `dépôt/nom` impose le dépôt, `aur/nom` l'AUR |
| `upgrade` | Mettre à jour tout le système. `--no-aur` laisse l'AUR de côté |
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

Ce qui manque est installé après confirmation. Vos favoris et collections s'ajoutent à ceux qui existent.

## Apparence et touches

Dans `~/.config/tuiverse/config.toml` :

```toml
colors = "light"      # dark, light, contrast, terminal, none
icons = "unicode"     # none, unicode, nerd (police Nerd Fonts requise)

[theme]               # facultatif : nom, numéro de 0 à 255 ou #rrggbb
accent = "#ff79c6"

[keys]                # facultatif : une touche par commande
remove = "X"
```

- Couleurs : `text`, `background`, `accent`, `dim`, `good`, `warn`, `selected-text`, `selected-background`.
- Commandes : `quit`, `help`, `search`, `down`, `up`, `first`, `last`, `details`, `list`, `sort`, `scan`, `check`, `install`, `upgrade`, `upstream`, `remove`, `favorite`, `hide`, `classify`, `launch-with`, `note`, `collections`, `dashboard`.

## Limites

- Les opérations quittent l'interface le temps de s'exécuter. C'est voulu : dans un panneau intégré, votre mot de passe passerait par TUIverse.
- Pas de logos graphiques, seulement un symbole par catégorie.

- La dernière version d'un projet demande `git`. Elle reste « inconnue » si ses étiquettes ne suivent pas une numérotation claire, ou si le catalogue ne connaît pas son dépôt.
- Les dépendances d'un paquet AUR ne figurent pas dans l'aperçu : c'est Paru ou Yay qui les affiche.
- Un paquet en conflit avec un autre, comme `gvim` avec `vim`, est refusé dès l'aperçu. Installez-le avec `pacman`, qui propose le remplacement.
- Vérifier les dépôts demande `pacman-contrib` (`checkupdates`). Sans lui, TUIverse signale que des mises à jour peuvent manquer.
- L'AUR demande Paru ou Yay, installé dans `/usr/bin`. **Aucun des deux n'a encore été testé pour de vrai** : le format de leurs réponses vient de leur code source.
- Un paquet `-git` reste « inconnu » si l'AUR n'annonce rien de plus récent.
- Seuls les paquets **pacman** sont lus (Arch Linux, CachyOS). Ailleurs, les programmes sont trouvés, mais sans version ni origine.
- La détection n'est pas exhaustive. L'analyse statique dit qu'un programme *peut* occuper l'écran, ce qui est aussi vrai de certaines commandes. L'[étude](docs/01-etude.md) donne des chiffres.

## Compilation

```bash
cargo build --release
```

Rust 1.88 ou plus récent. Pour un binaire entièrement statique, ajoutez `--target x86_64-unknown-linux-musl`.

## Fichiers

| Emplacement | Contenu |
|---|---|
| `~/.config/tuiverse/config.toml` | `extra_paths = ["/opt/outils"]`, `language = "fr"`, [apparence et touches](#apparence-et-touches), `standard_paths = false` pour s'en tenir au `PATH`, `aur_helper = "yay"` (ou `"paru"`, `"none"`) |
| `~/.local/share/tuiverse/library.toml` | Vos favoris, corrections, notes, collections et profils. Le seul fichier à sauvegarder |
| `~/.local/state/tuiverse/history.jsonl` | Applications lancées et dates, sans les arguments |
| `~/.local/state/tuiverse/operations.jsonl` | Journal des installations, mises à jour et suppressions |
| `~/.cache/tuiverse/` | Peut être supprimé à tout moment |

## Licence

Code : MIT ou Apache-2.0, au choix. Catalogue : CC0.
