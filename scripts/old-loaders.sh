#!/bin/sh
# Downloads the desktop loaders of older Ember releases, each with that
# release's version.json, into <out>/<release>/.
#
#   sh scripts/old-loaders.sh <out> [<release>...]
#
# web/discord.json's `loaders` maps a Discord build this Ember no longer
# runs on to the last release that did. web/tools/bundle-plugins.ts checks
# the ones downloaded into web/loaders against the CRC-32 their release
# listed, and lists them in version.json's `discord_loaders`. The launchers
# fetch them from that release's assets, so they are never uploaded again.
#
# Read with gh (GH_TOKEN) from GITHUB_REPOSITORY, so a fake gh early on PATH
# runs this offline.
set -eu

out=${1:?usage: $0 <out> [<release>...]}
shift
repo=${GITHUB_REPOSITORY:-Comasss/ember}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for release in "$@"; do
   case $release in
      v[0-9]*.[0-9]*.[0-9]*) ;;
      *)
         echo "$release is not a release tag" >&2
         exit 1
         ;;
   esac
   case ${release#v} in
      *[!0-9.]*)
         echo "$release is not a release tag" >&2
         exit 1
         ;;
   esac
   [ -f "$out/$release/version.json" ] && continue
   mkdir -p "$work/$release" "$out/$release"
   if ! gh release download "$release" --repo "$repo" --dir "$work/$release" \
      --pattern version.json --pattern 'libphoenix-linux-*.so' \
      --pattern 'libphoenix-macos-*.dylib' --pattern 'phoenix-windows-*.dll'; then
      echo "Couldn't download $release's loaders" >&2
      exit 1
   fi
   for file in "$work/$release"/*; do
      case ${file##*/} in
         version.json) ;;
         *) [ -f "$file" ] && [ ! -L "$file" ] && cp "$file" "$out/$release/" ;;
      esac
   done
   # Last, so a release with version.json is a complete one.
   cp "$work/$release/version.json" "$out/$release/version.json"
   rm -rf "${work:?}/$release"
   echo "Downloaded $release's desktop loaders into $out/$release"
done
