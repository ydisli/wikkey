#!/bin/sh
# Builds Wikkey and installs it in /Applications, where Launchpad, Spotlight and the
# Accessibility list find it.
#
#   scripts/install-mac.sh
#
# A copy of Wikkey that is running keeps running; quit it and open the one in
# /Applications. The Accessibility permission follows the signature, so a copy signed
# with the same certificate keeps it.
set -eu
cd "$(dirname "$0")/.."

scripts/bundle-mac.sh
target=/Applications/Wikkey.app
lsregister=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister

# Replace the installed copy as a whole, so no file of an older version stays behind.
staging=$(mktemp -d /Applications/.Wikkey-install.XXXXXX)
ditto build/Wikkey.app "$staging/Wikkey.app"
if [ -e "$target" ]; then
    mv "$target" "$staging/old.app"
fi
mv "$staging/Wikkey.app" "$target"
rm -rf "$staging"

codesign --verify --strict "$target"
# Known to Launch Services at its new place; the build copy is not offered as a second Wikkey.
"$lsregister" -f "$target"
"$lsregister" -u "$PWD/build/Wikkey.app" 2>/dev/null || true
echo "Installed $target"
