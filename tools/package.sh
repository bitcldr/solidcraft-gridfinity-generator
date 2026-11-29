#!/bin/sh
# Builds the plugin and zips the package for Preferences › Plugins › Install plugin…: the
# manifest, the component and the icons, without the tests.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
"$root/tools/build.sh"
cd "$root/gridfinity"
rm -f "$root/gridfinity.zip"
zip -q -r "$root/gridfinity.zip" plugin.json gridfinity.wasm icons
echo "$root/gridfinity.zip"
