# TUIverse

Trouve les applications terminal installées sur votre machine et indique d'où elles viennent.

[English version](README.md)

**État : début de développement.** Cette version détecte et explique. Elle ne lance, n'installe, ne met à jour et ne supprime encore rien, et n'a pas encore d'interface plein écran. Voir la [feuille de route](docs/02-conception.md#9-feuille-de-route).

## Ce qu'elle fait

- **Aucun programme n'est exécuté pour savoir ce qu'il est.** Les fichiers sont seulement lus.
- **Chaque verdict est expliqué** : `tuiverse info <app>` montre les preuves, `tuiverse classify` corrige.
- **L'inconnu reste inconnu.** Une version ou un dépôt manquant n'est jamais inventé.
- **Rien ne quitte votre machine.** Cette version n'accède pas au réseau.

| Commande | Rôle |
|---|---|
| `scan` | Résumé. `--full` ignore les analyses en cache |
| `list` | Applications détectées. `--all` inclut tous les programmes |
| `info <app>` | Preuves, paquets, copies, liens |
| `doctor` | Gestionnaires, répertoires, problèmes |
| `classify <app> <type>` | Corriger un verdict |
| `hide`, `unhide`, `add <chemin>` | Ajuster la liste |

`scan`, `list`, `info` et `doctor` acceptent `--json`.

## Limites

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
| `~/.config/tuiverse/config.toml` | `extra_paths = ["/opt/outils"]`, `language = "fr"` |
| `~/.local/share/tuiverse/library.toml` | Vos corrections. Le seul fichier à sauvegarder |
| `~/.cache/tuiverse/` | Peut être supprimé à tout moment |

## Licence

Code : MIT ou Apache-2.0, au choix. Catalogue : CC0.
