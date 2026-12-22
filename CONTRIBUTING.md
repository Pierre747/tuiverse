# Contributing

```bash
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

`tests/arch.sh`, `tests/updates.sh` and `tests/operations.sh` are the end-to-end tests. Their headers give the container commands.

## Add an application to the catalog

Create `crates/core/catalog/<id>.toml`:

```toml
id = "bottom"                      # same as the file name
name = "bottom"
interface = "tui"                  # tui, or hybrid if it is also a plain command
commands = ["btm"]                 # what is typed, not the package name
categories = ["system-monitoring"] # keys are in crates/core/src/catalog.rs
language = "Rust"                  # optional
homepage = "https://github.com/ClementTsang/bottom"

[description]                      # one line, 120 bytes at most
en = "Graphical process and system monitor"
fr = "Moniteur graphique de processus et du système"   # optional

[packages]
pacman = ["bottom"]                # official repository or AUR
```

- Write the description yourself. Do not copy it from another list: awesome-tuis, for one, has no license.
- There is no field for installation commands, on purpose.
- `cargo test` validates every entry.

## Add a package manager

1. Create a module in `crates/adapters/src/` and implement `PackageManager` (`crates/core/src/adapter.rs`).
2. Register it in `available()`.
3. Test the parsing with fixtures, including damaged ones.

Rules:

- Ownership comes from the manager's file lists, never from a similar name.
- Call programs through `command.rs`: absolute path, separate arguments, no shell.
- What cannot be determined is `Unknown` or a warning, never a guess.

## Add a language

Add a variant to `Lang` in `crates/tuiverse/src/lang.rs`. The compiler lists what is missing.
