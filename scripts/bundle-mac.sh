#!/bin/sh
# Builds build/Wikkey.app for use on the Mac it is built on.
#
#   scripts/bundle-mac.sh            release build, signed for development if a
#                                    development certificate is in the keychain
#   WIKKEY_SIGN=- scripts/bundle-mac.sh    ad-hoc signature
#
# macOS ties the Accessibility permission to the signature. With an ad-hoc signature
# the permission has to be given again after every build; with a certificate it stays.
set -eu
cd "$(dirname "$0")/.."

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
app=build/Wikkey.app

cargo build --release -p wikkey-app
bin=target/release/wikkey

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$bin" "$app/Contents/MacOS/Wikkey"
cp LICENSE "$app/Contents/Resources/LICENSE.txt"

set_dir=$(mktemp -d)
iconset="$set_dir/Wikkey.iconset"
mkdir "$iconset"
for size in 16 32 128 256 512; do
    "$bin" --icon "$iconset/icon_${size}x${size}.png" --size "$size"
    "$bin" --icon "$iconset/icon_${size}x${size}@2x.png" --size $((size * 2))
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/Wikkey.icns"
rm -rf "$set_dir"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Wikkey</string>
    <key>CFBundleDisplayName</key><string>Wikkey</string>
    <key>CFBundleIdentifier</key><string>com.slipperysign.wikkey</string>
    <key>CFBundleExecutable</key><string>Wikkey</string>
    <key>CFBundleIconFile</key><string>Wikkey</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>LSMinimumSystemVersion</key><string>11.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.utilities</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSPrincipalClass</key><string>NSApplication</string>
    <key>NSHumanReadableCopyright</key><string>The Wikkey authors. MIT licence.</string>
</dict>
</plist>
PLIST

identity=${WIKKEY_SIGN:-$(security find-identity -v -p codesigning 2>/dev/null | awk '/Apple Development/ { print $2; exit }')}
identity=${identity:--}
codesign --force --options runtime --sign "$identity" "$app" 2>&1 | grep -v "replacing existing signature" || true
codesign --verify --strict "$app"
if [ "$identity" = "-" ]; then
    echo "$app $version, ad-hoc signature"
else
    echo "$app $version, signed for development"
fi
