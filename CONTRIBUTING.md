# Contributing

```bash
cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
```

`tests/arch.sh`, `tests/updates.sh` and `tests/operations.sh` are the end-to-end tests. Their headers give the container commands.

Three fuzz targets cover what TUIverse reads but did not write: `binary` (programs), `files` (desktop entries, catalog, selections), `managers` (answers of package managers). They need a nightly compiler and `cargo-fuzz`:

```bash
cargo +nightly fuzz run managers fuzz/corpus/managers fuzz/seeds/managers
```

A new parser goes in `crates/adapters/src/fuzzing.rs`.

## Add an application to the catalog

The quickest way: [fill in the form](https://github.com/Pierre747/tuiverse/issues/new?template=application.yml). To write the entry yourself, see the [guide](crates/core/catalog/README.md). No Rust needed.

## Add a package manager

1. Create a module in `crates/adapters/src/` and implement `PackageManager` (`crates/core/src/adapter.rs`).
2. Register it in `available()`.
3. Test the parsing with fixtures, including damaged ones.

Rules:

- Ownership comes from the manager's file lists, never from a similar name.
- Call programs through `command.rs`: absolute path, separate arguments, no shell.
- What cannot be determined is `Unknown` or a warning, never a guess.

## Wording

The program speaks American English only. Its texts are all in `crates/tuiverse/src/words.rs`.
