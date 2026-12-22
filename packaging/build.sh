#!/bin/bash
# Builds what a release contains, into target/dist.
# Usage: packaging/build.sh x86_64|aarch64
# Needs cargo-about, cargo-deb and cargo-generate-rpm.
set -euo pipefail
cd "$(dirname "$0")/.."
arch=$1
target=$arch-unknown-linux-musl
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -1)
name=tuiverse-$version-$arch-linux
dist=$PWD/target/dist
# The same sources give the same archives.
SOURCE_DATE_EPOCH=${SOURCE_DATE_EPOCH:-$(git log -1 --format=%ct)}
export SOURCE_DATE_EPOCH

mkdir -p "$dist"
cargo build --release --locked -p tuiverse --target "$target"
cargo about generate --locked --fail -m crates/tuiverse/Cargo.toml \
  -c packaging/about.toml -o target/THIRD-PARTY.md packaging/about.hbs

stage=$(mktemp -d)
trap 'rm -r "$stage"' EXIT
mkdir "$stage/$name"
install -m755 "target/$target/release/tuiverse" "$stage/$name/"
install -m644 README.md README.fr.md CHANGELOG.md LICENSE-MIT LICENSE-APACHE \
  target/THIRD-PARTY.md "$stage/$name/"
tar -C "$stage" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$SOURCE_DATE_EPOCH" \
  -c "$name" | gzip -n9 >"$dist/$name.tar.gz"

cargo deb --no-build --no-strip --locked -p tuiverse --target "$target" -o "$dist/"
cargo generate-rpm -p crates/tuiverse --target "$target" -o "$dist/"
ls -l "$dist"
