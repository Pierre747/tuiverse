# Guide

**English** · [Français](fr.md) · [Español](es.md) · [TUIverse](../../README.md)

Everything TUIverse does. New here? Read the first two sections, the rest can wait.

- [Install](#install)
- [The interface](#the-interface)
- [Common tasks](#common-tasks)
- [What it promises](#what-it-promises)
- [A living catalog](#a-living-catalog)
- [Commands](#commands)
- [Package managers](#package-managers)
- [Launch profiles](#launch-profiles)
- [Moving to another machine](#moving-to-another-machine)
- [Appearance and keys](#appearance-and-keys)
- [Files](#files)
- [If something goes wrong](#if-something-goes-wrong)
- [Limits](#limits)
- [License](#license)

## Install

Download the file for your system from the [latest release](https://github.com/Pierre747/tuiverse/releases/latest), open a terminal in its folder, and run the command. On ARM64, replace `x86_64` with `aarch64`; there is no ready-made Arch package for ARM, use the AppImage.

| System | Command |
|---|---|
| Arch, CachyOS, Manjaro, EndeavourOS | `sudo pacman -U ./tuiverse-x86_64.pkg.tar.zst` |
| Debian, Ubuntu, Mint, Pop!_OS | `sudo apt install ./tuiverse-x86_64.deb` |
| Fedora, AlmaLinux, Rocky | `sudo dnf install ./tuiverse-x86_64.rpm` |
| openSUSE | `sudo zypper install --allow-unsigned-rpm ./tuiverse-x86_64.rpm` |

The packages add TUIverse to the menu of your desktop. They are not signed, which some package managers point out. To update it, see [Updating TUIverse](#updating-tuiverse).

### AppImage

One file that runs on any Linux, with nothing to install. Allow it to run, in the properties of the file or with this command, then double-click it:

```bash
chmod +x tuiverse-x86_64.AppImage
```

TUIverse opens in a terminal window, and offers to join your applications menu. It then copies itself to `~/.local/bin`: you can delete the download. `tuiverse menu --remove` undoes it.

It uses FUSE, present on most systems. If it says that it cannot mount itself, this option unpacks it for the time of the run instead:

```bash
./tuiverse-x86_64.AppImage --appimage-extract-and-run
```

### Archive

`tuiverse-…-x86_64-linux.tar.gz` holds the program alone. It is static: unpack it, put `tuiverse` where you like. It already has the right to run: extract it, then double-click `tuiverse`, as for the AppImage.

### Check a download

Get `SHA256SUMS` from the same release, then:

```bash
sha256sum --check --ignore-missing SHA256SUMS
```

### Build it yourself

With Rust 1.88 or later:

```bash
git clone https://github.com/Pierre747/tuiverse
```

```bash
cargo install --path tuiverse/crates/tuiverse --locked
```

At the first start on a desktop, TUIverse offers to join your applications menu, with its icon. `tuiverse menu` does the same at any time.

### Updating TUIverse

In the tab `Updates`, `v` also looks for a newer TUIverse. It then comes first in the list: Enter shows what will happen, `y` accepts it. TUIverse downloads the file from GitHub, checks it against the published checksum, and starts again. An AppImage or an archive is replaced where it is, without a password. A package is installed by your package manager. In a terminal: `tuiverse upgrade tuiverse`.

Built with Cargo, or installed by someone else's package? Update it the same way as you installed it.

**Two copies.** An AppImage tried first, then a package: the old copy may open instead of the new one. Since version 1.1.4, TUIverse says so when it opens, shows where both are, and `y` deletes the old one. Your favorites, notes and settings stay. It only deletes its own file, in your home directory, that no package manager installed. Otherwise it tells you what to uninstall. To see the copies yourself: `type -a tuiverse`.

### Uninstall TUIverse

| Installed with | Command |
|---|---|
| Arch | `sudo pacman -R tuiverse-bin` |
| Debian, Ubuntu | `sudo apt remove tuiverse` |
| Fedora | `sudo dnf remove tuiverse` |
| openSUSE | `sudo zypper remove tuiverse` |
| AppImage | delete the file |

Your settings stay in the directories listed under [Files](#files).

## The interface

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
| `o` | Choose what the first tab shows: favorites, recently opened, hidden, every program |
| `s` | Change the order |
| `a` | Open with arguments, in another directory, or another copy |
| `f` `x` `c` | Favorite, hide, correct the type. `c` then `TUI` adds a program to your apps |
| `n` `t` | Write a note, choose collections. `/#name` finds a collection |
| `p` | Ask the project itself for its latest version |
| `D` | Dashboard |
| `r` | Look for installed applications again |
| `?` `q` | Help, quit |

## Common tasks

**Find out what is installed.** Open TUIverse: it is the first tab.

**Install an app.** Tab `Catalog`, or `/` and a few words. Enter shows the command; `y` accepts it.

**Install something the catalog does not have.** `/`, type its name, then choose "Not here? Press Enter to search your package managers online".

**Uninstall.** Choose the app, then `d` or the red button. `Tab` in the window also removes the dependencies nothing else needs. Your personal files stay.

**Update.** Tab `Updates`, `v` to check, then `u` for one app or `U` for everything.

**Hide what does not interest you.** `x`. To get it back: `o`, then Hidden, then `x` again.

## What it promises

- **Nothing is ever run to find out what it is.** Files are only read. Only what you launch is started, directly and without a shell.
- **Every verdict is explained**: `tuiverse info <app>` shows the evidence, and `tuiverse classify` corrects it.
- **Unknown stays unknown.** A missing version or repository is never made up.
- **No network unless you ask.** Searching repositories, checking for updates and installing go through your package managers. The AUR, crates.io, npm, the Go proxy and PyPI then receive the words you search, or the names of what you installed from them. `disabled_managers` leaves some out. Checking for updates also reads the latest version of TUIverse on GitHub. `p` asks the git repository of the chosen project. The catalog is only downloaded if you agreed: once a day, from GitHub, the same file for everyone. It holds descriptions and package names, never a command. To change your mind, press `r` in the catalog, or write `catalog_updates = true` or `false` in `config.toml`. `tuiverse catalog --refresh` downloads it at once. Nothing else leaves your machine.
- **Nothing changes without confirmation.** Every operation first shows the exact command and the packages it touches. The package manager then asks its own questions in your terminal, where `sudo` asks for the password. TUIverse never sees it.
- **Never a partial update on Arch.** If updates are waiting, installing a package updates the whole system, and says so.

## A living catalog

Every week:

- **We look for new terminal apps**: on GitHub, in public lists such as [awesome-ratatui](https://github.com/ratatui/awesome-ratatui) and [Terminal Trove](https://terminaltrove.com/), and among those [proposed by their developers](https://github.com/Pierre747/tuiverse/issues/new?template=application.yml).
- **We check each one before it enters**: a real full-screen interface, an open-source license, a published version, and a package that a manager known to TUIverse can install. Nothing is added on a guess, or without the approval of the project.
- **We check those already there**: is the project still alive, do its packages still exist? Abandoned ones are no longer offered. If you have one, it stays installed and TUIverse still recognizes it.

This happens on our side. TUIverse does not search the web from your machine: it downloads the result once a day, if you agreed.

## Commands

Every command works without the interface, for scripts or by habit. `tuiverse <command> --help` explains one.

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
| `upgrade [application]` | Update the whole system, or one application. `--no-aur` leaves the AUR aside, `--manager flatpak` updates what comes from Flatpak. `tuiverse` updates TUIverse itself |
| `remove <application>` | Remove. `--unneeded` also removes dependencies nothing else needs |
| `log` | Operations done with TUIverse |
| `upstream <application>` | Latest version published by the project, read from its git tags |
| `draft <command>`, `check-entry <file>` | To [contribute to the catalog](../../crates/core/catalog/README.md) |
| `scan` | Summary. `--full` ignores cached analyses |
| `list` | Verified applications. `--all` includes every program |
| `info <app>` | Evidence, packages, copies, links |
| `doctor` | Package managers, directories, problems |
| `menu` | Add TUIverse to the applications menu, with its icon, when no package did. `--remove` takes it out |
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
- With `pipx` and `uv`, a terminal app is sometimes an optional part of its package. TUIverse asks for it: `qbit-ops[tui]`. Installed without it, the app does not open: uninstall it, then install it again from TUIverse.
- A version you pinned yourself, a package on hold, or a program from a git repository or a directory, is left alone.

## Launch profiles

Some apps only open with one more word, like `qbit-ops tui`. For those of the catalog, TUIverse adds it.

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

## Files

| Path | Content |
|---|---|
| `~/.config/tuiverse/config.toml` | `extra_paths = ["/opt/tools"]`, [appearance and keys](#appearance-and-keys), `standard_paths = false` to only use the `PATH`, `aur_helper = "yay"` (or `"paru"`, `"none"`), `disabled_managers = ["npm"]`, `catalog_updates = false` |
| `~/.local/share/tuiverse/library.toml` | Your favorites, corrections, notes, collections and profiles. The only file worth backing up |
| `~/.local/state/tuiverse/history.jsonl` | Applications launched and when, without arguments |
| `~/.local/state/tuiverse/operations.jsonl` | Log of installs, updates and removals |
| `~/.cache/tuiverse/` | Can be deleted at any time |

## If something goes wrong

**An app is missing.** `tuiverse doctor` lists the directories searched and the problems found. Add a program with `tuiverse add <path>`, or a directory with `extra_paths`. TUIverse only lists the terminal apps it is sure of: those of its catalog, and those you confirm. The others are in the menu `o`, under "Every program": there, `c` then `TUI` adds one to your apps.

**Something in the list is not a terminal app.** `x` hides it, `c` corrects its type.

**The colors look poor.** Your terminal announces only 256 colors. If it supports more, start it with `COLORTERM=truecolor`.

**No animations.** They are off through SSH and stop after a minute without a key. `animations = true` turns them on through SSH too.

**Selecting text does not work.** Hold Shift, or set `mouse = false`.

**Updates seem to be missing on Arch.** Install `pacman-contrib`.

**Something else?** [Tell us](https://github.com/Pierre747/tuiverse/issues), with the output of `tuiverse doctor`. Read it first: it contains names of directories.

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
- Detection is not exhaustive. Static analysis says that a program *can* take over the screen, which is also true of some command-line tools. The [study](../01-etude.md) (in French) gives figures.

## License

Code: MIT or Apache-2.0, at your option. Catalog: CC0.
