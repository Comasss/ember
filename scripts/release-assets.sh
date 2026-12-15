#!/bin/sh
# Lays out one release's assets, flat, in <dist> from the build workflow's
# artifacts in <artifacts>: the desktop loaders and Windows launchers under
# the names the launchers and the runtime fetch, the install scripts, every
# plugin component with index.json, version.json and discord.json, and
# SHA256SUMS over all of them.
#
#   sh scripts/release-assets.sh <artifacts> <dist>
#
# Runs web/tools/bundle-plugins.ts, which needs Node 24, and
# scripts/old-loaders.sh when web/discord.json maps old loaders, which needs
# gh and GH_TOKEN.
set -eu

usage="usage: $0 <artifacts> <dist>"
art=$(cd "${1:?$usage}" && pwd)
dist=${2:?$usage}
root=$(cd "$(dirname "$0")/.." && pwd)
plugins=$root/web/plugins

# <artifact> <file> <asset>
take() {
   if [ ! -f "$art/$1/$2" ]; then
      echo "The $1 artifact has no $2" >&2
      exit 1
   fi
   cp "$art/$1/$2" "$plugins/$3"
}
take ember-windows-x86_64 phoenix.dll phoenix-windows-x86_64.dll
take ember-windows-x86_64 phoenix-inject.exe ember-windows-x86_64.exe
take ember-windows-aarch64 phoenix.dll phoenix-windows-aarch64.dll
take ember-windows-aarch64 phoenix-inject.exe ember-windows-aarch64.exe
take ember-linux-x86_64 libphoenix.so libphoenix-linux-x86_64.so
take ember-linux-aarch64 libphoenix.so libphoenix-linux-aarch64.so
take ember-macos-aarch64 libphoenix.dylib libphoenix-macos-arm64.dylib
take ember-macos-x86_64 libphoenix.dylib libphoenix-macos-x86_64.dylib
take ember-windows-x86_64 ember-installer.exe ember-installer-windows-x86_64.exe
take ember-windows-aarch64 ember-installer.exe ember-installer-windows-aarch64.exe
take ember-linux-x86_64 ember-installer ember-installer-linux-x86_64
take ember-linux-aarch64 ember-installer ember-installer-linux-aarch64
take ember-macos-aarch64 ember-installer ember-installer-macos-arm64
take ember-macos-x86_64 ember-installer ember-installer-macos-x86_64
for script in ember-linux.sh ember-macos.sh install-discord.sh; do
   cp "$root/scripts/$script" "$plugins/$script"
done
cp "$art"/ember-plugins/plugins-wasm/*.wasm "$plugins/"

olds=$(node -p "[...new Set(Object.values(JSON.parse(require('fs').readFileSync(
   process.argv[1], 'utf8')).loaders ?? {}).map((l) => l.release))].join(' ')" "$root/web/discord.json")
if [ -n "$olds" ]; then
   # shellcheck disable=SC2086 # one word per release tag
   sh "$root/scripts/old-loaders.sh" "$root/web/loaders" $olds
fi
(cd "$root" && node web/tools/bundle-plugins.ts --packed "$art/ember-plugins/manifests.jsonl")
if [ ! -f "$root/web/version.json" ]; then
   echo "bundle-plugins.ts wrote no version.json" >&2
   exit 1
fi

mkdir -p "$dist"
find "$plugins" -maxdepth 1 -type f ! -name '.*' -exec cp {} "$dist/" \;
cp "$root/web/version.json" "$root/web/discord.json" "$dist/"
(cd "$dist" && sha256sum -- * > SHA256SUMS)
echo "Laid out $(ls "$dist" | wc -l) assets in $dist"
