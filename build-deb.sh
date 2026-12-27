#!/bin/bash
# build-deb.sh [VERSION]: debs/satchel-sdk_VERSION_ARCH.deb, the `satchel` command and the
# library. It brings small link files for the window libraries MAN already has, so that making
# apps needs no development packages.
set -euo pipefail; cd "$(dirname "$0")"
V=${1:-0.3.0} A=$(dpkg --print-architecture) T=$(dpkg-architecture -qDEB_HOST_MULTIARCH)
cargo build --release -p satchel-cli
D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
install -Dm755 target/release/satchel "$D/usr/bin/satchel"
S="$D/usr/share/satchel-sdk"; mkdir -p "$S"
./toolchain.sh "$D/usr/lib/satchel-sdk"
git ls-files Cargo.toml LICENSE README.md crates templates examples | grep -v gitignore | cpio -pdm --quiet "$S"
L="$D/usr/lib/satchel-sdk"; mkdir -p "$L/link" "$L/pkgconfig"
# name in pkg-config, version it has at least, library, its file, what it needs
while read -r pc ver lib so needs; do
  ln -s "/usr/lib/$T/$so" "$L/link/lib$lib.so"
  printf 'Name: %s\nDescription: %s, as it comes with MAN\nVersion: %s\nRequires: %s\nLibs: -L/usr/lib/satchel-sdk/link -l%s\nCflags:\n' "$pc" "$pc" "$ver" "$needs" "$lib" > "$L/pkgconfig/$pc.pc"
done <<'P'
glib-2.0 2.84.0 glib-2.0 libglib-2.0.so.0
gobject-2.0 2.84.0 gobject-2.0 libgobject-2.0.so.0 glib-2.0
gio-2.0 2.84.0 gio-2.0 libgio-2.0.so.0 gobject-2.0
cairo 1.18.0 cairo libcairo.so.2
cairo-gobject 1.18.0 cairo-gobject libcairo-gobject.so.2 cairo gobject-2.0
pango 1.56.0 pango-1.0 libpango-1.0.so.0 gobject-2.0
pangocairo 1.56.0 pangocairo-1.0 libpangocairo-1.0.so.0 pango cairo
gdk-pixbuf-2.0 2.42.0 gdk_pixbuf-2.0 libgdk_pixbuf-2.0.so.0 gio-2.0
graphene-gobject-1.0 1.10.8 graphene-1.0 libgraphene-1.0.so.0 gobject-2.0
gtk4 4.18.0 gtk-4 libgtk-4.so.1 gio-2.0 pangocairo cairo-gobject gdk-pixbuf-2.0 graphene-gobject-1.0
libadwaita-1 1.7.0 adwaita-1 libadwaita-1.so.0 gtk4
P
mkdir -p "$D/DEBIAN" "$D/usr/share/doc/satchel-sdk"; cp LICENSE "$D/usr/share/doc/satchel-sdk/copyright"
cat > "$D/DEBIAN/control" <<C
Package: satchel-sdk
Version: $V
Architecture: $A
Maintainer: MAN Corporation <noreply@mancorporation.com>
Depends: man-satchel (>= 0.2), libgtk-4-1 (>= 4.18), libadwaita-1-0 (>= 1.7), libc6 (>= 2.41), curl
Section: devel
Priority: optional
Description: Make apps for MAN
 The satchel command and the Satchel library for Rust.
C
# Cargo builds an app's copy of the library again only when the files look newer.
printf '#!/bin/sh\nset -e\n[ "$1" != configure ] || find /usr/share/satchel-sdk -type f -exec touch {} +\n' > "$D/DEBIAN/postinst"; chmod 755 "$D/DEBIAN/postinst"
chmod -R go-w "$D"; mkdir -p debs; dpkg-deb --root-owner-group -Zxz -b "$D" "debs/satchel-sdk_${V}_$A.deb"
