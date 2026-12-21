#!/bin/sh
# Builds and runs the command-line checks on macOS. Needs only the Swift
# compiler that comes with Xcode; nothing is downloaded.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
root="$(dirname "$here")"
out="${TMPDIR:-/tmp}/wikkey-ipad-tests"
mkdir -p "$out"
swiftc -swift-version 5 -o "$out/checks" "$root"/Shared/Core/*.swift "$here/main.swift"
"$out/checks" "$root/Boards"
