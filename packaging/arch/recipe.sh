#!/bin/sh
# Write the weirdnet-relay Arch recipe for a release: PKGBUILD (pkgver set, sha256sums filled),
# weirdnet-relay.install and .SRCINFO in OUT_DIR, and with --archive the TAUR upload archive
# (weirdnet-relay-PKGVER-taur.tar.gz) in that directory.
#
#     recipe.sh VERSION OUT_DIR [--sums FILE] [--archive DIR]
#
# The hashes come from FILE (sha256sum lines: HASH  NAME) or, without --sums, from the release's
# SHA256SUMS on GitHub. .SRCINFO comes from `makepkg --printsrcinfo` when makepkg is on PATH (the
# Arch build containers), otherwise from the vendored release tool (`weirdnet-release taur-srcinfo`).
# In a git checkout with cargo it also runs `weirdnet-release taur-check` on the result.
# WEIRDNET_RELEASE overrides the tool command (default: scripts/weirdnet-release/run).
set -eu
HERE=$(cd "$(dirname "$0")" && pwd)
ROOT=$(cd "$HERE/../.." && pwd)
REPO=https://github.com/WeirdBrains/weirdnet-relay
WR=${WEIRDNET_RELEASE:-$ROOT/scripts/weirdnet-release/run}
die() { echo "recipe.sh: $*" >&2; exit 1; }

[ $# -ge 2 ] || die "usage: recipe.sh VERSION OUT_DIR [--sums FILE] [--archive DIR]"
V=${1#v}; OUT=$2; shift 2
SUMS=; ARCHIVE=
while [ $# -gt 0 ]; do
  case $1 in
    --sums) [ $# -ge 2 ] || die "--sums needs a FILE"; SUMS=$2; shift 2 ;;
    --sums=*) SUMS=${1#--sums=}; shift ;;
    --archive) [ $# -ge 2 ] || die "--archive needs a DIR"; ARCHIVE=$2; shift 2 ;;
    --archive=*) ARCHIVE=${1#--archive=}; shift ;;
    *) die "unknown argument: $1" ;;
  esac
done

# pkgver: 0.2.0-alpha.1 -> 0.2.0alpha1 (the same rule as weirdnet-release).
echo "$V" | grep -Eq '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-(alpha|beta|rc)\.[1-9][0-9]*)?$' \
  || die "version '$V' is not MAJOR.MINOR.PATCH or MAJOR.MINOR.PATCH-(alpha|beta|rc).N"
PKGVER=$(echo "$V" | sed -E 's/-(alpha|beta|rc)\.([0-9]+)$/\1\2/')
if [ "$V" = 0.1.0 ] && [ -z "$SUMS" ]; then
  die "0.1.0's release tarballs predate the package layout (no examples/, no packaged relay.toml); the first release for TAUR is 0.1.1"
fi

T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
if [ -n "$SUMS" ]; then
  cp "$SUMS" "$T/sums"
else
  curl -fsSL --max-time 60 -o "$T/sums" "$REPO/releases/download/v$V/SHA256SUMS" || die "can't download v$V's SHA256SUMS"
fi

# The tarballs are named by the release version (0.2.0-alpha.1), not pkgver (0.2.0alpha1).
sed -e "0,/^pkgver=.*/s//pkgver=$PKGVER/" -e "0,/^pkgrel=.*/s//pkgrel=1/" \
    -e "s|v\${pkgver}/weirdnet-relay-\${pkgver}-|v$V/weirdnet-relay-$V-|g" \
    -e "s|cd \"\${srcdir}/weirdnet-relay-\${pkgver}-|cd \"\${srcdir}/weirdnet-relay-$V-|g" \
    "$HERE/PKGBUILD" > "$T/PKGBUILD"
for ARCH in x86_64 aarch64; do
  NAME=weirdnet-relay-$V-$ARCH-linux.tar.gz
  H=$(awk -v n="$NAME" '$1 ~ /^[0-9a-f]{64}$/ && NF == 2 { f = $2; sub(/^\*/, "", f); if (f == n) h = $1 } END { print h }' "$T/sums")
  [ -n "$H" ] || die "no sha256 for $NAME"
  [ "$(grep -c "^sha256sums_$ARCH=(.*)\$" "$T/PKGBUILD")" = 1 ] || die "PKGBUILD has no sha256sums_$ARCH line"
  sed -i "s/^sha256sums_$ARCH=(.*)\$/sha256sums_$ARCH=('$H')/" "$T/PKGBUILD"
done
grep -qx 'pkgname=weirdnet-relay' "$T/PKGBUILD" || die "PKGBUILD pkgname is not weirdnet-relay"

mkdir -p "$OUT"
cp "$T/PKGBUILD" "$OUT/PKGBUILD"
cp "$HERE/weirdnet-relay.install" "$OUT/weirdnet-relay.install"
if command -v makepkg >/dev/null 2>&1; then
  (cd "$OUT" && makepkg --printsrcinfo) > "$T/srcinfo" || die "makepkg --printsrcinfo failed"
  [ -s "$T/srcinfo" ] || die "makepkg --printsrcinfo printed nothing"
  cp "$T/srcinfo" "$OUT/.SRCINFO"
else
  "$WR" taur-srcinfo "$OUT" --tool builtin >/dev/null
fi
if command -v cargo >/dev/null 2>&1 && git -C "$ROOT" rev-parse --git-dir >/dev/null 2>&1; then
  "$WR" --repo "$ROOT" taur-check "$V" "$OUT" >/dev/null || die "recipe not ready (see above)"
fi
echo "$OUT"

if [ -n "$ARCHIVE" ]; then
  # NAME/PKGBUILD, NAME/.SRCINFO and NAME/weirdnet-relay.install, like weirdnet-release's TAUR pack.
  mkdir -p "$ARCHIVE" "$T/pack/weirdnet-relay"
  cp "$OUT/PKGBUILD" "$OUT/.SRCINFO" "$OUT/weirdnet-relay.install" "$T/pack/weirdnet-relay/"
  chmod 755 "$T/pack/weirdnet-relay"; chmod 644 "$T/pack/weirdnet-relay/"*  "$T/pack/weirdnet-relay/.SRCINFO"
  A=$(cd "$ARCHIVE" && pwd)/weirdnet-relay-$PKGVER-taur.tar.gz
  tar -C "$T/pack" --format=ustar --owner=0 --group=0 --numeric-owner --no-recursion -czf "$A" \
    weirdnet-relay weirdnet-relay/PKGBUILD weirdnet-relay/.SRCINFO weirdnet-relay/weirdnet-relay.install
  echo "$A"
fi
