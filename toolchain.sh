#!/bin/bash
# toolchain.sh FOLDER: the compiler and linker the SDK brings, from Debian 13's packages.
# It lives in a folder of its own and never touches the system's. Because it links against
# Debian 13's C library, apps run on every MAN, not only on one as new as the developer's.
# DEBS=folder: use (and keep) the downloaded packages there.
set -euo pipefail
OUT=$(realpath -m "$1") DEBS=${DEBS:-$(mktemp -d)} T=$(dpkg-architecture -qDEB_HOST_MULTIARCH) G=14
N=${T//_/-}
mkdir -p "$DEBS" "$OUT"; cd "$DEBS"
P=(gcc-$G-$N cpp-$G-$N libgcc-$G-dev libgcc-s1 binutils-$N libbinutils libctf0 libctf-nobfd0 libsframe1 libisl23 libmpc3 libmpfr6 libgmp10
   libzstd1 libjansson4 zlib1g libc6-dev libc6 linux-libc-dev pkgconf-bin libpkgconf3)
for p in "${P[@]}"; do compgen -G "${p}_*.deb" >/dev/null || apt-get download "$p"; done
X=$(mktemp -d); trap 'rm -rf "$X"' EXIT
for p in "${P[@]}"; do dpkg-deb -x "${p}"_*.deb "$X"; dpkg-deb -f "${p}"_*.deb Package Version Source | paste -sd' ' >> "$X/versions"; done
R="$OUT/root"; mkdir -p "$R/usr/bin" "$R/usr/lib/$T" "$R/usr/libexec/gcc/$T/$G" "$R/usr/lib/gcc/$T" "$OUT/libs" "$OUT/tools" "$OUT/licenses" "$OUT/bin"
cp -a "$X/usr/bin/$T-gcc-$G" "$R/usr/bin/"
for f in cc1 collect2; do cp -a "$X/usr/libexec/gcc/$T/$G/$f" "$R/usr/libexec/gcc/$T/$G/"; done
cp -a "$X/usr/lib/gcc/$T/$G" "$R/usr/lib/gcc/$T/"; rm -f "$R/usr/lib/gcc/$T/$G"/lib{asan,tsan,lsan,ubsan,hwasan}*
cp -a "$X/usr/include" "$R/usr/"
# What programs are linked with: the C library, not the tools' own libraries.
for p in libc6 libc6-dev libgcc-s1; do dpkg-deb --fsys-tarfile "${p}"_*.deb | tar -x -C "$R" --wildcards "./usr/lib/$T/*"; done
rm -rf "$R/usr/lib/$T/gconv" "$R/usr/lib/$T/audit"
ln -sfn usr/lib "$R/lib"; [ -d "$R/usr/lib64" ] || ln -sfn "lib/$T" "$R/usr/lib64"; ln -sfn usr/lib64 "$R/lib64"
for l in bfd opcodes ctf sframe isl mpc mpfr gmp zstd jansson z pkgconf; do cp -a "$X/usr/lib/$T/lib$l"[-.]*so* "$OUT/libs/"; done
for t in as ld ld.bfd ar ranlib nm objcopy strip; do f=$(readlink -f "$X/usr/bin/$T-$t"); cp "$f" "$OUT/tools/$t"; done
cp "$X/usr/bin/pkgconf" "$OUT/tools/pkgconf"
for p in "${P[@]}"; do d="$X/usr/share/doc/$p/copyright"; [ -f "$d" ] && cp -L "$d" "$OUT/licenses/$p"; done
{ echo "These programs are Debian 13's, unchanged. Their source: https://snapshot.debian.org, by the names and versions below."; echo; cat "$X/versions"; } > "$OUT/licenses/README"
cat > "$OUT/bin/cc" <<C
#!/bin/sh
D=\$(dirname "\$(readlink -f "\$0")")/..
export LD_LIBRARY_PATH="\$D/libs"
exec "\$D/root/usr/bin/$T-gcc-$G" --sysroot="\$D/root" -B"\$D/tools/" -fno-use-linker-plugin -Wl,--allow-shlib-undefined "\$@"
C
for t in ar pkgconf; do printf '#!/bin/sh\nD=$(dirname "$(readlink -f "$0")")/..\nLD_LIBRARY_PATH="$D/libs" exec "$D/tools/%s" "$@"\n' $t > "$OUT/bin/$t"; done
chmod 755 "$OUT"/bin/*; chmod -R go-w "$OUT"; du -sh "$OUT" | cut -f1
