# TUIverse

Find and start the terminal applications installed on your machine, and see where they come from.

[Version française](README.fr.md)

![Installed applications and details of the selected one](docs/interface.png)

**Status: version 1.0, tested in containers but not yet on many real machines.** TUIverse detects, explains, launches, installs, updates and removes, with the [package managers](#package-managers) of Arch, Debian, Ubuntu and Fedora, and those of programming languages. See the [roadmap](docs/02-conception.md#9-feuille-de-route) (in French).

## Interface

`tuiverse` opens the interface. Three tabs:

- **Installed**: your terminal applications, marked `● Installed` in green.
- **Catalog**: applications you can install.
- **Updates**: those with something newer.

Type `/`, a few letters, then Enter to open an application. The search covers what is installed, then the catalog, and offers to ask your package managers online. Leaving an application brings you back to the list.

What can be done with the selected application is always shown as buttons: open, update, uninstall, install. They work with the keyboard and the mouse. In most terminals, hold Shift to select text.

| Key | Action |
|---|---|
| Enter | Open, or install what is not here yet |
| `/` | Search |
| `d`, Del | Uninstall |
| `i` | Install |
| `u` | Update this application. If it comes from the repositories of Arch: the whole system, as Arch requires |
| `U` | Update everything |
| `v` | Check for updates |
| arrows, `j` `k`, `g` `G` | Move |
| ← →, Tab, `1` `2` `3` | Change tab |
| `l` `h` | Read the details, back to the list |
| `o` | Choose what the first tab shows: favorites, recently opened, not in the catalog, hidden, every program |
| `s` | Change the order |
| `a` | Open with arguments, in another directory, or another copy |
| `f` `x` `c` | Favorite, hide, correct the type |
| `n` `t` | Write a note, choose collections. `/#name` finds a collection |
| `p` | Ask the project itself for its latest version |
| `D` | Dashboard |
| `r` | Look for installed applications again |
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
- **No network unless you ask.** Searching repositories, checking for updates and installing go through your package managers. The AUR, crates.io, npm, the Go proxy and PyPI then receive the words you search, or the names of what you installed from them. `disabled_managers` leaves some out. `p` asks the git repository of the chosen project. Nothing else leaves your machine.
- **Nothing changes without confirmation.** Every operation first shows the exact command and the packages it touches. The package manager then asks its own questions in your terminal, where `sudo` asks for the password. TUIverse never sees it.
- **Never a partial update on Arch.** If updates are waiting, installing a package updates the whole system, and says so.

| Command | Purpose |
|---|---|
| `launch <app> [arguments]` | Start without opening the interface. `--profile <name>` uses a profile |
| `export`, `import <file>` | Get your applications back on another machine |
| `note <app> [text]` | Show or write a note |
| `tag`, `untag <app> <collection>` | Put in a collection, shown by `list --collection` |
| `catalog [words]` | Applications of the catalog, installed or not |
| `search <words>` | Search in everything your package managers offer |
| `updates` | Check for updates. `--all` includes every package |
| `install <package>` | Install. `repository/name` chooses the repository, `aur/name` the AUR, `cargo:name` another manager |
| `upgrade [application]` | Update the whole system, or one application. `--no-aur` leaves the AUR aside, `--manager flatpak` updates what comes from Flatpak |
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

## Package managers

The manager of the system answers first. For another one, write its name: `tuiverse install npm:gtop`.

| Manager | Reads and removes | Search | Update one | Update all |
|---|---|---|---|---|
| `pacman`, with Paru or Yay | yes | yes | AUR only | yes |
| `apt` | yes | yes | yes | yes |
| `dnf` 4 and 5 | yes | yes | yes | yes |
| `flatpak` | yes | yes | yes | yes |
| `brew`, formulae only | yes | yes | yes | yes |
| `cargo` | yes | yes | yes | no |
| `npm`, global packages | yes | yes | yes | no |
| `pipx`, `uv` | yes | no: PyPI offers none | yes | yes |
| `go` | yes | no: Go offers none | yes | no |

- **Anyone can publish** on crates.io, PyPI, npm or as a Go module, and installing may run code of the author. TUIverse says so each time. Applications of the catalog are marked `TUI`: the names of their packages were checked.
- What a program is needed for stays: if removing it would remove others, TUIverse refuses.
- npm never installs into a directory of the system. Homebrew never runs as root.
- Go cannot uninstall: TUIverse shows and runs `rm` on the program itself.
- A version you pinned yourself, a package on hold, or a program from a git repository or a directory, is left alone.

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

What is missing is installed after confirmation, from another manager if the catalog knows one there. Your favorites and collections are added to those already there.

## Appearance and keys

In `~/.config/tuiverse/config.toml`:

```toml
colors = "light"      # dark, light, contrast, terminal, none
icons = "unicode"     # none, unicode, nerd (needs a Nerd Fonts font)
animations = false    # default: on, except through SSH
mouse = false         # default: on

[theme]               # optional: name, number from 0 to 255, or #rrggbb
accent = "#ff79c6"

[keys]                # optional: one key per command
remove = "X"
```

- Colors: `text`, `background`, `accent`, `dim`, `good`, `warn`, `danger`, `selected-text`, `selected-background`.
- Animations stop after a minute without a key, and when the window loses the focus.
- The exact colors need a terminal that announces them (`COLORTERM=truecolor`). Others get the nearest of 256, without the lights behind the title.
- Commands: `quit`, `help`, `search`, `down`, `up`, `first`, `last`, `details`, `list`, `view`, `sort`, `scan`, `check`, `install`, `upgrade`, `upgrade-all`, `upstream`, `remove`, `favorite`, `hide`, `classify`, `launch-with`, `note`, `collections`, `dashboard`.

## Limits

- Operations leave the interface while they run. This is on purpose: in an embedded panel, your password would go through TUIverse.
- No graphical logos, only one symbol per category.

- The latest version of a project needs `git`. It stays "unknown" if its tags do not follow a clear numbering, or if the catalog does not know its repository.
- The dependencies of an AUR package are not in the preview: Paru or Yay shows them.
- A package that conflicts with another, like `gvim` with `vim`, is refused at the preview. Install it with `pacman`, which offers the replacement.
- Checking the repositories needs `pacman-contrib` (`checkupdates`). Without it, TUIverse says that updates may be missing.
- The AUR needs Paru or Yay, installed in `/usr/bin`. **Neither has been tested for real yet**: the form of their answers comes from their source code.
- A `-git` package stays "unknown" unless the AUR announces something newer.
- DNF only simulates as root: the preview shows what you asked for, and DNF itself shows the rest before asking.
- With `dnf` and `flatpak`, packages held back by their own settings are not marked.
- `--unneeded` only works with `pacman`, `apt` and `dnf`.
- Homebrew must belong to you or to root. Casks are not handled.
- Cargo keeps the features you chose, not other options such as `--git`.
- Zypper, apk, XBPS, Portage, Nix and Snap are not handled. There, programs are found but without version or origin.
- Detection is not exhaustive. Static analysis says that a program *can* take over the screen, which is also true of some command-line tools. The [study](docs/01-etude.md) gives figures.

## Install

Each [release](https://github.com/Pierre747/tuiverse/releases) has files for x86-64 and ARM64 (`aarch64`), with their checksums in `SHA256SUMS`.

| System | Command, in the directory of the file |
|---|---|
| Debian, Ubuntu | `sudo apt install ./tuiverse_1.0.0-1_amd64.deb` |
| Fedora, AlmaLinux | `sudo dnf install ./tuiverse-1.0.0-1.x86_64.rpm` |
| Any Linux | Unpack `tuiverse-1.0.0-x86_64-linux.tar.gz` and put `tuiverse` in your `PATH` |

The program is static: it needs no library. The packages are not signed, which `dnf` points out.

## Build

```bash
cargo build --release
```

Rust 1.88 or later. For a fully static binary, add `--target x86_64-unknown-linux-musl`.

## Files

| Path | Content |
|---|---|
| `~/.config/tuiverse/config.toml` | `extra_paths = ["/opt/tools"]`, `language = "en"`, [appearance and keys](#appearance-and-keys), `standard_paths = false` to only use the `PATH`, `aur_helper = "yay"` (or `"paru"`, `"none"`), `disabled_managers = ["npm"]` |
| `~/.local/share/tuiverse/library.toml` | Your favorites, corrections, notes, collections and profiles. The only file worth backing up |
| `~/.local/state/tuiverse/history.jsonl` | Applications launched and when, without arguments |
| `~/.local/state/tuiverse/operations.jsonl` | Log of installs, updates and removals |
| `~/.cache/tuiverse/` | Can be deleted at any time |

## License

Code: MIT or Apache-2.0, at your option. Catalog: CC0.
