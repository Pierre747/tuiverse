# Ajouter une application au catalogue

[English version](README.md)

Pressé ? [Remplissez le formulaire](https://github.com/Pierre747/tuiverse/issues/new?template=application.yml).

Un fichier par application. Il faut connaître l'application, pas Rust.

## 1. Commencer l'entrée

Si l'application est installée :

```bash
tuiverse draft <commande> > crates/core/catalog/<id>.toml
```

Sinon, ou sans TUIverse, copiez ceci :

```toml
id = "bottom"
name = "bottom"
interface = "tui"
commands = ["btm"]
categories = ["system-monitoring"]
language = "Rust"
homepage = "https://github.com/ClementTsang/bottom"

[description]
en = "Graphical process and system monitor"
fr = "Moniteur graphique de processus et du système"

[packages]
pacman = ["bottom"]
```

## 2. La compléter

| Champ | Contenu |
|---|---|
| `id` | Minuscules, chiffres et `-`. Identique au nom du fichier |
| `name` | Tel que le projet l'écrit |
| `interface` | `tui`, ou `hybrid` si c'est aussi souvent une commande ordinaire |
| `commands` | Ce qu'on tape, pas le nom du paquet. Toutes, si les distributions diffèrent |
| `needs_arguments` | Facultatif. `true` si la commande seule n'affiche qu'une erreur ou son aide. TUIverse demande alors quoi ouvrir |
| `subcommand` | Facultatif. Le mot qui ouvre l'application quand la commande seule ne le fait pas : `tui` pour `qbit-ops tui`. Pas avec `needs_arguments` |
| `retired` | Facultatif. `true` si le projet est abandonné : il n'est plus proposé, mais reste reconnu là où il est installé |
| `categories` | Une ou plusieurs, la principale d'abord. Voir plus bas |
| `tags` | Facultatif. D'autres mots pour la recherche, comme `["cpu", "processes"]` |
| `language` | Facultatif. Langage de programmation principal |
| `homepage` | En `https` |
| `repository` | Facultatif. Adresse `https` du dépôt git, si `homepage` n'en est pas déjà un sur GitHub, GitLab ou Codeberg. Sert à demander la dernière version |
| `description` | Une ligne en anglais (`en`), 120 octets au plus. `fr` est bienvenu, pas obligatoire |
| `packages` | Noms exacts, par gestionnaire. `pacman` : dépôts officiels ou AUR. Les autres, tous facultatifs : `apt`, `dnf`, `flatpak`, `brew`, `cargo`, `npm`, `pipx`, `uv`, `go` (chemin du paquet principal). Seulement les paquets du projet lui-même : `python3 tests/names.py <fichier>` propose ceux qu'il sait vérifier. Avec `pipx` et `uv`, les parties facultatives suivent le nom : `qbit-ops[tui]` |

Catégories : `system-monitoring`, `file-managers`, `network`, `development`, `git`, `text-editors`, `multimedia`, `audio`, `productivity`, `communication`, `internet`, `security`, `databases`, `web-browsing`, `radio-sdr`, `games`, `utilities`, `other`. Un petit outil qui n'entre nulle part ailleurs va dans `utilities`.

Règles :

- L'application occupe tout le terminal, comme `htop`. Une commande qui affiche seulement du texte, ou qui lit des commandes ligne par ligne comme un shell, n'a pas sa place ici.
- Dans le doute, abstenez-vous. Une commande souvent prise pour une application va dans `not-apps.txt`.
- Un client que le service n'autorise pas, comme pour WhatsApp, le dit dans sa description : « non officiel », et ce que risque le compte.
- Écrivez la description vous-même. Ne la copiez pas d'une autre liste : awesome-tuis, par exemple, n'a pas de licence.
- Il n'y a pas de champ pour une commande d'installation, volontairement.

## 3. La vérifier

```bash
tuiverse check-entry crates/core/catalog/<id>.toml
```

Sans TUIverse, `cargo test -p tuiverse-core` vérifie toutes les entrées, et `cargo run -- check-entry <fichier>` seulement la vôtre.

## 4. Ouvrir une pull request

La CI vérifie à nouveau l'entrée, puis que les paquets existent et fournissent la commande. Pour l'AUR, elle vérifie seulement que le paquet existe. Les noms pour `dnf` et `flatpak` ne sont pas vérifiés.

Chaque semaine, la CI contrôle aussi tout le catalogue, car des paquets sont renommés ou retirés.

## Projets abandonnés

Chaque semaine, `python3 tests/activity.py` regarde aussi les projets eux-mêmes. Un projet est retiré si son auteur l'a archivé, s'il a disparu deux semaines de suite, ou si rien n'a changé depuis 24 mois et que ni Arch ni un paquet Debian ne le maintient. L'âge seul ne suffit pas : un programme terminé fonctionne toujours. Un projet qui reprend est proposé à nouveau.

## Licence

Les données de ce répertoire sont versées au domaine public sous [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/deed.fr). En proposant une entrée, vous l'acceptez.
