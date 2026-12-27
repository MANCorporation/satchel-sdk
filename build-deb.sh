#!/bin/bash
# build-deb.sh [VERSION]: debs/satchel-sdk_VERSION_ARCH.deb, the `satchel` command and the
# library (see stage.sh). TOOLS=folder: what toolchain.sh made, to not fetch it again.
set -euo pipefail; cd "$(dirname "$0")"
V=${1:-0.4.0} A=$(dpkg --print-architecture)
cargo build --release -p satchel-cli
D=$(mktemp -d); trap 'rm -rf "$D"' EXIT
install -Dm755 target/release/satchel "$D/usr/bin/satchel"
W=$(mktemp -d); trap 'rm -rf "$D" "$W"' EXIT
./stage.sh "$W/s" ${TOOLS:+"$TOOLS"}
mkdir -p "$D/usr/share" "$D/usr/lib"; mv "$W/s/library" "$D/usr/share/satchel-sdk"; mv "$W/s/tools" "$D/usr/lib/satchel-sdk"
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
