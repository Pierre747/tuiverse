# TUIverse

Trouve et lance les applications terminal installées sur votre machine, et indique d'où elles viennent.

[English version](README.md)

![Liste des applications et fiche détaillée](docs/interface.png)

**État : version 0.1, début de développement.** Cette version détecte, explique et lance. Elle n'installe, ne met à jour et ne supprime encore rien. Voir la [feuille de route](docs/02-conception.md#9-feuille-de-route).

## Interface

`tuiverse` ouvre l'interface. Tapez `/`, quelques lettres, puis Entrée pour lancer une application. En la quittant, vous revenez à la liste.

| Touche | Action |
|---|---|
| Entrée | Lancer |
| `a` | Lancer avec des arguments, dans un autre répertoire ou une autre copie |
| `/` | Rechercher : nom, commande, paquet, description, catégorie |
| `j` `k`, flèches, `g` `G` | Se déplacer |
| `l` `h` | Fiche, liste |
| Tab | Vue suivante : favoris, mises à jour, dépôts, récentes, hors catalogue, masquées, tous les programmes |
| `s` | Changer le tri |
| `f` `x` `c` | Favori, masquer, corriger le type |
| `r` | Relancer l'analyse |
| `v` | Vérifier les mises à jour |
| `?` `q` | Aide, quitter |

## Principes

- **Aucun programme n'est exécuté pour savoir ce qu'il est.** Les fichiers sont seulement lus. Seul ce que vous lancez s'exécute, directement et sans shell.
- **Chaque verdict est expliqué** : `tuiverse info <app>` montre les preuves, `tuiverse classify` corrige.
- **L'inconnu reste inconnu.** Une version ou un dépôt manquant n'est jamais inventé.
- **Pas de réseau sans demande.** Seules la recherche dans les dépôts et la vérification des mises à jour l'utilisent, par pacman, Paru ou Yay. L'AUR reçoit alors les mots cherchés, ou les noms de vos paquets hors dépôts. Rien d'autre ne quitte votre machine.
- **Aucune modification du système.** Les mises à jour sont vérifiées sur une copie des bases de pacman.

## Commandes

| Commande | Rôle |
|---|---|
| `launch <app> [arguments]` | Lancer sans ouvrir l'interface |
| `search <mots>` | Chercher dans les dépôts et l'AUR |
| `updates` | Vérifier les mises à jour. `--all` inclut tous les paquets |
| `scan` | Résumé. `--full` ignore les analyses en cache |
| `list` | Applications détectées. `--all` inclut tous les programmes |
| `info <app>` | Preuves, paquets, copies, liens |
| `doctor` | Gestionnaires, répertoires, problèmes |
| `classify <app> <type>` | Corriger un verdict |
| `favorite`, `unfavorite`, `hide`, `unhide`, `add <chemin>` | Ajuster la liste |

`scan`, `list`, `info`, `search`, `updates` et `doctor` acceptent `--json`.

## Limites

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
| `~/.config/tuiverse/config.toml` | `extra_paths = ["/opt/outils"]`, `language = "fr"`, `colors = "dark"` (ou `"terminal"`, `"none"`), `standard_paths = false` pour s'en tenir au `PATH`, `aur_helper = "yay"` (ou `"paru"`, `"none"`) |
| `~/.local/share/tuiverse/library.toml` | Vos favoris et corrections. Le seul fichier à sauvegarder |
| `~/.local/state/tuiverse/history.jsonl` | Applications lancées et dates, sans les arguments |
| `~/.cache/tuiverse/` | Peut être supprimé à tout moment |

## Licence

Code : MIT ou Apache-2.0, au choix. Catalogue : CC0.
