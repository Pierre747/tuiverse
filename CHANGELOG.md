# Changelog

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
