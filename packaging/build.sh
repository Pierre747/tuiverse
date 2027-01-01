#!/bin/bash
# Builds what a release contains, into target/dist.
# Usage: packaging/build.sh x86_64|aarch64
# Needs cargo-about, cargo-deb, cargo-generate-rpm and mksquashfs.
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
install -m644 README.md CHANGELOG.md LICENSE-MIT LICENSE-APACHE target/THIRD-PARTY.md \
  crates/tuiverse/desktop/tuiverse.desktop crates/tuiverse/desktop/tuiverse.{svg,png} "$stage/$name/"
tar -C "$stage" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$SOURCE_DATE_EPOCH" \
  -c "$name" | gzip -n9 >"$dist/$name.tar.gz"

cargo deb --no-build --no-strip --locked -p tuiverse --target "$target" -o "$dist/tuiverse-$arch.deb"
cargo generate-rpm -p crates/tuiverse --target "$target" -o "$dist/tuiverse-$arch.rpm"

# An AppImage is a small program that mounts the archive stuck behind it. This
# one is static and needs no libfuse: github.com/AppImage/type2-runtime
case $arch in
  x86_64) sum=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d ;;
  aarch64) sum=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444 ;;
esac
runtime=target/appimage-runtime-$arch
echo "$sum  $runtime" | sha256sum --check --status 2>/dev/null ||
  curl -fsSL --retry 3 -o "$runtime" \
    "https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-$arch"
echo "$sum  $runtime" | sha256sum --check
app=$stage/AppDir
install -Dm755 "target/$target/release/tuiverse" "$app/usr/bin/tuiverse"
install -Dm644 -t "$app/usr/share/doc/tuiverse" LICENSE-MIT LICENSE-APACHE target/THIRD-PARTY.md
install -m644 crates/tuiverse/desktop/tuiverse.desktop crates/tuiverse/desktop/tuiverse.svg "$app/"
install -m644 crates/tuiverse/desktop/tuiverse.png "$app/.DirIcon"
ln -s usr/bin/tuiverse "$app/AppRun"
mksquashfs "$app" "$stage/squashfs" -root-owned -noappend -comp zstd -quiet -no-progress
cat "$runtime" "$stage/squashfs" >"$dist/tuiverse-$arch.AppImage"
# Another TUIverse reads the version there, as in the program itself: copies.rs
printf '\ncatalog-%s.json\n' "$version" >>"$dist/tuiverse-$arch.AppImage"
chmod 755 "$dist/tuiverse-$arch.AppImage"
ls -l "$dist"
