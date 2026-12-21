#!/bin/sh
# Makes a release build of Wikkey for macOS: signed with a Developer ID, notarised by
# Apple, stapled and checked. It uploads the app to Apple's notary service and nowhere
# else. It publishes nothing.
#
# Needs, once:
#   a "Developer ID Application" certificate in the keychain
#   xcrun notarytool store-credentials wikkey     (the password stays in the keychain)
#
#   scripts/release-mac.sh
set -eu
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

if [ -n "$(git status --porcelain)" ]; then
    echo "The working tree has changes. Commit them first." >&2
    exit 1
fi
if ! grep -q "^## $version\$" CHANGELOG.md; then
    echo "CHANGELOG.md has no section for $version." >&2
    exit 1
fi
identity=$(security find-identity -v -p codesigning | awk '/Developer ID Application/ { print $2; exit }')
if [ -z "$identity" ]; then
    echo "No Developer ID Application certificate in the keychain." >&2
    exit 1
fi

cargo test --workspace --release

n=1
while [ -e "build/signed-$version-rc$n" ]; do n=$((n + 1)); done
out="build/signed-$version-rc$n"

WIKKEY_SIGN=- scripts/bundle-mac.sh
mkdir -p "$out"
cp -R build/Wikkey.app "$out/Wikkey.app"
app="$out/Wikkey.app"

codesign --force --options runtime --timestamp --sign "$identity" "$app"
codesign --verify --strict --deep "$app"

zip="$out/Wikkey-$version.zip"
ditto -c -k --keepParent "$app" "$zip"
xcrun notarytool submit "$zip" --keychain-profile wikkey --wait
xcrun stapler staple "$app"
xcrun stapler validate "$app"
spctl --assess --type execute --verbose "$app"

rm "$zip"
ditto -c -k --keepParent "$app" "$zip"

built=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$app/Contents/Info.plist")
if [ "$built" != "$version" ]; then
    echo "The app says version $built, expected $version." >&2
    exit 1
fi
git tag "v$version-rc$n"
echo "$zip is ready. Tagged v$version-rc$n. Nothing was published."
echo "Rebuild the development app now (scripts/bundle-mac.sh) so that its permission keeps working."
