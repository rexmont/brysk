#!/bin/sh
# Copies ntfsmac's runtime into vendor/ntfsmac, so the app can carry it and the user installs
# nothing separately (Çanta.app/Contents/Resources/ntfs, see scripts/build-macos.sh).
#
#   scripts/vendor-ntfsmac.sh                    # from the installed Homebrew ntfsmac
#   scripts/vendor-ntfsmac.sh /path/to/prefix    # from another install of it
#
# Run it again after ntfsmac is updated: the app then mounts NTFS with the new one.
set -eu
cd "$(dirname "$0")/.."

PREFIX="${1:-$(brew --prefix ntfsmac 2>/dev/null || echo /opt/homebrew/opt/ntfsmac)}"
if [ ! -d "$PREFIX" ]; then
    echo "ntfsmac not found at $PREFIX (brew install ntfsmac, or pass its prefix)" >&2
    exit 1
fi
# The Homebrew prefix is a link (opt/ntfsmac -> Cellar/ntfsmac/<version>): the real folder has the version.
REAL=$(cd -P "$PREFIX" && pwd)

rm -rf vendor/ntfsmac
mkdir -p vendor/ntfsmac
ditto "$REAL/bin" vendor/ntfsmac/bin
ditto "$REAL/libexec" vendor/ntfsmac/libexec
if [ -d "$REAL/lib" ]; then
    ditto "$REAL/lib" vendor/ntfsmac/lib
fi
# The licence and third-party notices travel with the embedded runtime.
SRC="${NTFSMAC_SRC:-$(dirname "$PWD")/ntfsmac}"
for f in LICENSE THIRD_PARTY_LICENSES.md; do
    if [ -f "$SRC/$f" ]; then cp "$SRC/$f" vendor/ntfsmac/; fi
done
printf '%s\n' "$(basename "$REAL")" > vendor/ntfsmac/VERSION
echo "vendored ntfsmac $(basename "$REAL") ($(du -sh vendor/ntfsmac | cut -f1)) into vendor/ntfsmac"
