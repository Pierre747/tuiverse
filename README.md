# TUIverse

Find out which terminal applications are installed on your machine, and where they come from.

[Version française](README.fr.md)

**Status: early development.** This version detects and explains. It does not launch, install, update or remove anything yet, and has no graphical terminal interface yet. See the [roadmap](docs/02-conception.md#9-feuille-de-route) (in French).

## What it does

```text
$ tuiverse list
NAME      TYPE  CONFIDENCE  VERSION   ORIGIN
bottom    TUI   confirmed   0.11.4-1  pacman extra/bottom
lazygit   TUI   confirmed   0.68.0-1  pacman lazygit-git (foreign)
nvim      TUI   probable    unknown   /home/me/.local/bin/nvim
```

*(sample output)*

- **Nothing is ever run to find out what it is.** Files are only read.
- **Every verdict is explained**: `tuiverse info <app>` shows the evidence, and `tuiverse classify` corrects it.
- **Unknown stays unknown.** A missing version or repository is never made up.
- **Nothing leaves your machine.** This version makes no network access.

| Command | Purpose |
|---|---|
| `scan` | Summary. `--full` ignores cached analyses |
| `list` | Detected applications. `--all` includes every program |
| `info <app>` | Evidence, packages, copies, links |
| `doctor` | Package managers, directories, problems |
| `classify <app> <type>` | Correct a verdict |
| `hide`, `unhide`, `add <path>` | Adjust the list |

`scan`, `list`, `info` and `doctor` accept `--json`.

## Limits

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
| `~/.config/tuiverse/config.toml` | `extra_paths = ["/opt/tools"]`, `language = "en"` |
| `~/.local/share/tuiverse/library.toml` | Your corrections. The only file worth backing up |
| `~/.cache/tuiverse/` | Can be deleted at any time |

## License

Code: MIT or Apache-2.0, at your option. Catalog: CC0.
