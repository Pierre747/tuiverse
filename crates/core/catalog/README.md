# Add an application to the catalog

[Version française](README.fr.md)

In a hurry? [Fill in the form](https://github.com/Pierre747/tuiverse/issues/new?template=application.yml) instead.

One file per application. You need to know the application, not Rust.

## 1. Start the entry

With the application installed:

```bash
tuiverse draft <command> > crates/core/catalog/<id>.toml
```

Without it, or without TUIverse, copy this:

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

## 2. Fill it in

| Field | Content |
|---|---|
| `id` | Lowercase letters, digits and `-`. Same as the file name |
| `name` | As the project writes it |
| `interface` | `tui`, or `hybrid` if it is just as often an ordinary command |
| `commands` | What is typed, not the package name. All of them if distributions differ |
| `needs_arguments` | Optional. `true` if the command alone only prints an error or its help. TUIverse then asks what to open |
| `subcommand` | Optional. The word that opens the application when the command alone does not: `tui` for `qbit-ops tui`. Not with `needs_arguments` |
| `retired` | Optional. `true` when the project is abandoned: no longer offered, still recognized where it is installed |
| `categories` | One or more, the main one first. See below |
| `tags` | Optional. More words to search for, like `["cpu", "processes"]` |
| `language` | Optional. Main programming language |
| `homepage` | Must use `https` |
| `repository` | Optional. `https` address of the git repository, if `homepage` is not already one on GitHub, GitLab or Codeberg. Used to ask for the latest version |
| `description` | One line in `en`, 120 bytes at most. `fr` is welcome, not required |
| `packages` | Exact names by manager. `pacman`: from the official repositories or the AUR. Others, all optional: `apt`, `dnf`, `flatpak`, `brew`, `cargo`, `npm`, `pipx`, `uv`, `go` (path of the main package). Only packages of the project itself: `python3 tests/names.py <file>` proposes those it can verify. With `pipx` and `uv`, optional parts go with the name: `qbit-ops[tui]` |

Categories: `system-monitoring`, `file-managers`, `network`, `development`, `git`, `text-editors`, `multimedia`, `audio`, `productivity`, `communication`, `internet`, `security`, `databases`, `web-browsing`, `radio-sdr`, `games`, `utilities`, `other`. A small tool that fits nowhere else is in `utilities`.

Rules:

- The application takes over the terminal, like `htop`. A command that only prints text, or that reads commands line by line like a shell, does not belong here.
- When in doubt, leave it out. A command often taken for an application goes in `not-apps.txt`.
- A client that the service does not allow, as for WhatsApp, says so in its description: "Unofficial", and what the account risks.
- Write the description yourself. Do not copy it from another list: awesome-tuis, for one, has no license.
- There is no field for installation commands, on purpose.

## 3. Check it

```bash
tuiverse check-entry crates/core/catalog/<id>.toml
```

Without TUIverse, `cargo test -p tuiverse-core` checks every entry, and `cargo run -- check-entry <file>` only yours.

## 4. Open a pull request

The CI checks the entry again, then that the packages exist and ship the command. For the AUR, it can only check that the package exists. Names for `dnf` and `flatpak` are not checked.

Every week, the CI also checks the whole catalog, since packages get renamed or removed.

## Abandoned projects

Every week, `python3 tests/activity.py` also looks at the projects themselves. One is retired when its author archived it, when it has disappeared for two weeks in a row, or when nothing has changed for 24 months and neither Arch nor a Debian package maintains it. Age alone is not enough: a finished program still works. A project that comes back is offered again.

## License

Data in this directory is dedicated to the public domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/). By contributing an entry, you agree to this.
