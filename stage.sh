#!/bin/bash
# stage.sh FOLDER [TOOLS]: the SDK's files. FOLDER/tools: compiler, linker and small link files
# for the window libraries MAN already has, so that making apps needs no development packages.
# FOLDER/library: the library and the templates. TOOLS: a folder toolchain.sh made before.
set -euo pipefail; cd "$(dirname "$0")"
OUT=$(realpath -m "$1") T=$(dpkg-architecture -qDEB_HOST_MULTIARCH)
S="$OUT/library" L="$OUT/tools"; mkdir -p "$S"
if [ -n "${2:-}" ]; then cp -a "$2" "$L"; else ./toolchain.sh "$L"; fi
git ls-files Cargo.toml LICENSE README.md crates templates examples | grep -v gitignore | cpio -pdm --quiet "$S"
mkdir -p "$L/link" "$L/pkgconfig"
# name in pkg-config, version it has at least, library, its file, what it needs
while read -r pc ver lib so needs; do
  ln -s "/usr/lib/$T/$so" "$L/link/lib$lib.so"
  printf 'Name: %s\nDescription: %s, as it comes with MAN\nVersion: %s\nRequires: %s\nLibs: -L${pcfiledir}/../link -l%s\nCflags:\n' "$pc" "$pc" "$ver" "$needs" "$lib" > "$L/pkgconfig/$pc.pc"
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
gtksourceview-5 5.6.0 gtksourceview-5 libgtksourceview-5.so.0 gtk4
P
chmod -R go-w "$OUT"
