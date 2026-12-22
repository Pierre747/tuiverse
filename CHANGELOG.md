# Changelog

## 1.0.0 (unreleased)

- New interface: a large title over northern lights, three tabs (Installed, Catalog, Updates), and one search for everything.
- What can be done is shown as buttons, for the keyboard and the mouse. Installed applications are marked in green.
- Animations, which stop when nobody is there: `animations`, `mouse`.
- The program is in American English only. `language` in `config.toml` no longer means anything.
- Changed keys: `u` updates the selected application, `U` everything, `p` asks a project for its version, `o` chooses what is shown, ← → change tab.

- Packages for Debian, Ubuntu, Fedora and AlmaLinux, and archives that run on any Linux, for x86-64 and ARM64.
- Recipes for the AUR, and crates ready for crates.io.
- Everything TUIverse reads from programs, files and package managers is fuzzed.
- Known vulnerabilities and licenses of dependencies are checked by the CI. Packages include the licenses of what they contain.

## 0.5.0 (unreleased)

- Nine more package managers: APT, DNF 4 and 5, Flatpak, Homebrew, Cargo, pipx, uv, npm and Go. Their programs are read, searched where possible, installed, updated and removed.
- `install manager:name`, `upgrade <application>`, `upgrade --manager <name>`, and `i` to update one application.
- `import` translates packages of another system through the catalog, which now has 204 more package names.
- Removing a package that others need is refused everywhere.
- `disabled_managers` leaves a manager alone.
- Changed: a program of a package the catalog does not name is *probable* when its command is in the catalog.
- Changed: in `--dry-run --json`, an operation names its `manager`, and a plan may have a command to run `first`.

## 0.4.0 (unreleased)

- Launch profiles: arguments, directory and environment variables, saved from the launch form (`a`, then Ctrl-S) and used with `launch --profile`. Their content never appears in logs, exports or JSON.
- Notes (`n`, `note`) and collections (`t`, `tag`, `untag`), found with `/` and `/#name`.
- `export` writes the list of installed applications; `import` installs what is missing on another machine, after confirmation.
- Themes `light` and `contrast`, and your own colors in `[theme]`.
- Your own keys in `[keys]`; two commands on one key are refused.
- Optional symbol of the category in lists: `icons = "unicode"` or `"nerd"`.
- Dashboard: `D`.
- Changed: in `--dry-run --json`, an installation now has a list of `packages`.
- An older version refuses to open `library.toml` once it holds notes, collections or profiles, rather than lose them.

## 0.3.0 (unreleased)

- Catalog view and `catalog`: every application of the catalog, installed or not, with its category. `i` installs it.
- Latest version published by a project: `U` and `upstream`, read from its git tags.
- Contributing without Rust: `draft`, `check-entry`, a guide in English and French.
- The CI checks that packages of the catalog exist and ship their commands, on every change and every week.
- Fixed: in the Repositories view, `f`, `x`, `c` and `a` could act on an installed application that was not shown.

## 0.2.0 (unreleased)

- Install, update and remove: `install`, `upgrade`, `remove`, keys `i`, `u`, `d`. The command and the changes are shown first; `--dry-run` stops there.
- Never a partial update: a package is installed with the waiting updates, or alone when there are none.
- Log of operations: `log`.
- Search in the pacman repositories and the AUR: `search`, and the Repositories view.
- Update checks that leave the system untouched: `updates`, the Updates view, and the status in details.

## 0.1.0 (unreleased)

- Full-screen interface: search, views, sorting, details, favorites, help.
- Launch from the interface or with `launch`, with arguments and directory, and history.
- Terminal state is restored after every launch, including crashes, Ctrl-C and Ctrl-Z.
- Discovery of installed programs through the `PATH`, desktop entries and pacman.
- Classification with visible evidence, and manual corrections.
- Embedded catalog of 109 applications.
- Commands `scan`, `list`, `info`, `doctor`, `classify`, `hide`, `unhide`, `add`, in English and French.
