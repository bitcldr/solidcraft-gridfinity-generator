#!/bin/sh
# Builds the plugin and zips the package for Preferences › Plugins › Install plugin… and for a
# GitHub release: dist/gridfinity-<version>.zip with the manifest, the component and the icons,
# without the tests. Then checks the zip as SolidCraft's installer would.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
"$root/tools/build/build.sh"
version=$(python3 -c "import json, sys; print(json.load(open(sys.argv[1]))['version'])" "$root/gridfinity-generator/plugin.json")
zip_path="$root/dist/gridfinity-$version.zip"
mkdir -p "$root/dist"
rm -f "$zip_path"
cd "$root/gridfinity-generator"
zip -q -r "$zip_path" plugin.json gridfinity.wasm icons
"${SOLIDCRAFT_CLI:-solidcraft-cli}" plugin check "$zip_path" >/dev/null
echo "$zip_path"
