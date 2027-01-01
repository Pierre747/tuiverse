# Changelog

## 1.1.4

- **No old TUIverse in the way.** An AppImage tried first, then a package: the old copy kept opening instead of the new one. TUIverse now notices, shows both versions and where they are, and deletes the old one if you agree. Nothing else is touched. `tuiverse doctor` and `tuiverse updates` tell it too.

## 1.1.3

- **Apps that open with one more word.** Some commands hold both a terminal app and ordinary commands, and only open with a word, like `qbit-ops tui`. TUIverse adds it. `a` shows it, and lets you change it.
- **Optional parts of Python packages.** With pipx and uv, TUIverse asks for the part that holds the terminal app, like `qbit-ops[tui]`.
- **A first app is found at once.** When an installation created `~/.local/bin`, the new app was only listed after starting TUIverse again.
- **New in the catalog:** qbit-ops, to watch and manage a qBittorrent server.

## 1.1.2

- **TUIverse updates itself.** `v` in the tab Updates also looks for a newer TUIverse. One confirmation, and it downloads the file, checks it, installs it the way it was installed, then starts again. An AppImage or an archive is replaced without a password; a package goes through your package manager. `tuiverse upgrade tuiverse` does the same.
- **Checking for updates always ends.** A package manager that never answered kept it waiting forever. Each one now has 90 seconds: the updates of the others are shown, with the name of the silent one. Meanwhile, the screen tells who is still awaited. The same goes for a search.

## 1.1.1

- **The icon shows at once, however TUIverse was installed.** Added to the menu from the AppImage or the archive, it could stay without its icon on KDE until the next session.
- **The menu is offered everywhere it is missing**, also when the program is already in its place: after `cargo install`, or put in `~/.local/bin` by hand. Nothing is copied then.
- The packages also bring the icon as a PNG, for the desktops that do not read SVG.

## 1.1.0

- **The catalog updates itself.** New apps arrive without a new version of TUIverse. It asks first, once: then one small download a day from GitHub, the same file for everyone. Nothing about you or your apps is sent. `r` in the catalog, or `tuiverse catalog --refresh`, does it at once.
- **Abandoned projects leave the catalog.** Every project is checked every week. An app that is no longer offered is still recognized where it is installed. castero and wiki-tui were archived by their authors.
- **New in the catalog:** Gitunia, a Git client built around the graph of commits, and lazyframe, a video editor. 169 applications in all.

## 1.0.3

- **24 more applications in the catalog**, 169 in all.
- To play and to look at: astroterm, chess-tui, gitlogue, Golazo, kew, Smassh, Terrascope, Tetrigo, Textual Paint, weathr.
- To work: ATAC, Caligula, gpg-tui, isd, lazyssh, rainfrog, RustNet, sqlit, termscp, whosthere.
- For every day: Bagels, Calcure, circumflex, jellyfin-tui.

## 1.0.2

- **Opens with a double-click.** Without a terminal, TUIverse now opens its own window in the one of your desktop, instead of stopping without a word.
- **Joins your applications menu.** Opened from the AppImage or the archive, it offers to add itself, with its icon and without a password. Open a newer file to replace it. `tuiverse menu` does the same, `tuiverse menu --remove` undoes it.

## 1.0.1

- **Only real terminal applications are listed**: those of the catalog, and those you confirm. Programs that merely contain what such applications are made of, like Fish, Deno or Oh My Posh, no longer appear. All of them stay under "Every program" (`o`), where `c` adds one to your apps.
- The catalog grows to 145 applications. GDB, pgcli and Atuin left it: they are command-line tools.
- An application that needs a file or an address, like `csvlens` or `less`, asks for it instead of failing.
- `list`, `scan` and `export` follow the same rule. `list --all` shows every program.
- Made a terminal app? A short [form](https://github.com/Pierre747/tuiverse/issues/new?template=application.yml) suggests it for the catalog.

## 1.0.0

First release.

- **Three tabs**: what is installed, what you can install, what has an update. One search for all of it, by keyboard or mouse.
- **Install, update and uninstall** through your own package managers: pacman and the AUR, APT, DNF, Flatpak, Homebrew, Cargo, npm, pipx, uv and Go. The exact command is shown before anything happens.
- **A catalog of 110 terminal applications**, open to contributions without writing any Rust.
- **Finds terminal applications installed by any means**, by reading files only: no program is run to find out what it is.
- Favorites, notes, collections, launch profiles, and a list to get your applications back on another machine.
- Five color themes, your own colors and keys, and animations that stop when nobody is there.
- Every feature also works as a command, many with `--json`.
- Packages for Arch, Debian, Ubuntu, Fedora, AlmaLinux and openSUSE, and an AppImage for any Linux. x86-64 and ARM64.

Not tried on real machines yet: Paru and Yay. See the [limits](https://github.com/Pierre747/tuiverse/blob/main/docs/guide/en.md#limits).
