# TUIverse

Find and start the terminal applications installed on your machine, and see where they come from.

[Version française](README.fr.md)

![List of applications and details, in French](docs/interface.png)

**Status: version 0.4, to be tried with care.** TUIverse detects, explains, launches, installs, updates and removes, on Arch Linux and CachyOS. See the [roadmap](docs/02-conception.md#9-feuille-de-route) (in French).

## Interface

`tuiverse` opens the interface. Type `/`, a few letters, then Enter to start an application. Leaving it brings you back to the list.

| Key | Action |
|---|---|
| Enter | Launch |
| `a` | Launch with arguments, in another directory, or another copy |
| `/` | Search names, commands, packages, descriptions, categories |
| `j` `k`, arrows, `g` `G` | Move |
| `l` `h` | Details, list |
| Tab | Next view: favorites, updates, catalog, repositories, recent, not in catalog, hidden, all programs |
| `s` | Change sort order |
| `f` `x` `c` | Favorite, hide, correct the type |
| `n` `t` | Write a note, choose collections. `/#name` finds a collection |
| `D` | Dashboard |
| `r` | Scan again |
| `v` | Check for updates |
| `i` | Install, from the Catalog and Repositories views. On an AUR package with an update: update it |
| `u` | Update the whole system |
| `d` | Remove |
| `U` | Ask the project itself for its latest version |
| `?` `q` | Help, quit |

## Commands

```text
$ tuiverse list
NAME      TYPE  CONFIDENCE  VERSION   ORIGIN
bottom    TUI   confirmed   0.11.4-1  pacman extra/bottom
lazygit   TUI   confirmed   0.68.0-1  pacman lazygit-git (foreign)
nvim      TUI   probable    unknown   /home/me/.local/bin/nvim
```

*(sample output)*

- **Nothing is ever run to find out what it is.** Files are only read. Only what you launch is started, directly and without a shell.
- **Every verdict is explained**: `tuiverse info <app>` shows the evidence, and `tuiverse classify` corrects it.
- **Unknown stays unknown.** A missing version or repository is never made up.
- **No network unless you ask.** Searching repositories, checking for updates and installing go through pacman, Paru or Yay. The AUR then receives the words you search, or the names of your packages from outside the repositories. `U` asks the git repository of the chosen project. Nothing else leaves your machine.
- **Nothing changes without confirmation.** Every operation first shows the exact command and the packages it touches. pacman, Paru or Yay then ask their own questions in your terminal, where `sudo` asks for the password. TUIverse never sees it.
- **Never a partial update.** If updates are waiting, installing a package updates the whole system, and says so.

| Command | Purpose |
|---|---|
| `launch <app> [arguments]` | Start without opening the interface. `--profile <name>` uses a profile |
| `export`, `import <file>` | Get your applications back on another machine |
| `note <app> [text]` | Show or write a note |
| `tag`, `untag <app> <collection>` | Put in a collection, shown by `list --collection` |
| `catalog [words]` | Applications of the catalog, installed or not |
| `search <words>` | Search the repositories and the AUR |
| `updates` | Check for updates. `--all` includes every package |
| `install <package>` | Install. `repository/name` chooses the repository, `aur/name` the AUR |
| `upgrade` | Update the whole system. `--no-aur` leaves the AUR aside |
| `remove <application>` | Remove. `--unneeded` also removes dependencies nothing else needs |
| `log` | Operations done with TUIverse |
| `upstream <application>` | Latest version published by the project, read from its git tags |
| `draft <command>`, `check-entry <file>` | To [contribute to the catalog](crates/core/catalog/README.md) |
| `scan` | Summary. `--full` ignores cached analyses |
| `list` | Detected applications. `--all` includes every program |
| `info <app>` | Evidence, packages, copies, links |
| `doctor` | Package managers, directories, problems |
| `classify <app> <type>` | Correct a verdict |
| `favorite`, `unfavorite`, `hide`, `unhide`, `add <path>` | Adjust the list |

`scan`, `list`, `info`, `search`, `updates` and `doctor` accept `--json`.

`install`, `upgrade`, `remove` and `import` accept `--dry-run`, which shows the plan and does nothing.

## Launch profiles

`a` opens a form: program, arguments, directory and variables (`NAME=value`, separated by spaces). Give it a name, then Ctrl-S saves it. Choose it later on the first line, or with `launch --profile`.

A profile may hold a secret. It is stored in clear text in `library.toml`, readable by you alone, and its content appears neither in logs nor in exports.

## Moving to another machine

```bash
tuiverse export > applications.toml
```

`--collection <name>` or `--favorites` narrows the list, `--notes` adds your notes. On the other machine:

```bash
tuiverse import applications.toml
```

What is missing is installed after confirmation. Your favorites and collections are added to those already there.

## Appearance and keys

In `~/.config/tuiverse/config.toml`:

```toml
colors = "light"      # dark, light, contrast, terminal, none
icons = "unicode"     # none, unicode, nerd (needs a Nerd Fonts font)

[theme]               # optional: name, number from 0 to 255, or #rrggbb
accent = "#ff79c6"

[keys]                # optional: one key per command
remove = "X"
```

- Colors: `text`, `background`, `accent`, `dim`, `good`, `warn`, `selected-text`, `selected-background`.
- Commands: `quit`, `help`, `search`, `down`, `up`, `first`, `last`, `details`, `list`, `sort`, `scan`, `check`, `install`, `upgrade`, `upstream`, `remove`, `favorite`, `hide`, `classify`, `launch-with`, `note`, `collections`, `dashboard`.

## Limits

- Operations leave the interface while they run. This is on purpose: in an embedded panel, your password would go through TUIverse.
- No graphical logos, only one symbol per category.

- The latest version of a project needs `git`. It stays "unknown" if its tags do not follow a clear numbering, or if the catalog does not know its repository.
- The dependencies of an AUR package are not in the preview: Paru or Yay shows them.
- A package that conflicts with another, like `gvim` with `vim`, is refused at the preview. Install it with `pacman`, which offers the replacement.
- Checking the repositories needs `pacman-contrib` (`checkupdates`). Without it, TUIverse says that updates may be missing.
- The AUR needs Paru or Yay, installed in `/usr/bin`. **Neither has been tested for real yet**: the form of their answers comes from their source code.
- A `-git` package stays "unknown" unless the AUR announces something newer.
- Only **pacman** packages are read (Arch Linux, CachyOS). Elsewhere, programs are found but without version or origin.
- Detection is not exhaustive. Static analysis says that a program *can* take over the screen, which is also true of some command-line tools. The [study](docs/01-etude.md) gives figures.

## Build

```bash
cargo build --release
```

Rust 1.88 or later. For a fully static binary, add `--target x86_64-unknown-linux-musl`.

## Files

| Path | Content |
|---|---|
| `~/.config/tuiverse/config.toml` | `extra_paths = ["/opt/tools"]`, `language = "en"`, [appearance and keys](#appearance-and-keys), `standard_paths = false` to only use the `PATH`, `aur_helper = "yay"` (or `"paru"`, `"none"`) |
| `~/.local/share/tuiverse/library.toml` | Your favorites, corrections, notes, collections and profiles. The only file worth backing up |
| `~/.local/state/tuiverse/history.jsonl` | Applications launched and when, without arguments |
| `~/.local/state/tuiverse/operations.jsonl` | Log of installs, updates and removals |
| `~/.cache/tuiverse/` | Can be deleted at any time |

## License

Code: MIT or Apache-2.0, at your option. Catalog: CC0.
