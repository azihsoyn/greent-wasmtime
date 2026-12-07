#!/bin/sh
# Publishes the vendored Wasmtime history that patches/ give to
# greent-wasmtime-vendor, keeping the previous one reachable: the current
# `main` is tagged (pin-<wasmtime rev>-<old commit>) before `main` moves, since
# earlier greent commits point at it. Then prints how to move the submodule.
# usage: scripts/publish-vendor.sh
set -eu
cd "$(dirname "$0")/.."
URL=${GREENT_VENDOR_URL:-https://github.com/azihsoyn/greent-wasmtime-vendor.git}
tmp=$(mktemp -d)
VENDOR_COMMIT=1 scripts/vendor-wasmtime.sh "$tmp" > /dev/null
repo="$tmp/wasmtime-src"
new=$(git -C "$repo" rev-parse HEAD)
old=$(git ls-remote "$URL" refs/heads/main | cut -f1)
if [ "$old" = "$new" ]; then
  echo "greent-wasmtime-vendor main is already $new"
  exit 0
fi
if [ -n "$old" ]; then
  rev=$(sed -n 's/^WASMTIME_REV=//p' scripts/vendor-wasmtime.sh | cut -c1-7)
  tag="pin-$rev-$(echo "$old" | cut -c1-7)"
  # The old commit must be here to be tagged; the new history does not have it.
  git -C "$repo" fetch --quiet "$URL" main
  git -C "$repo" push --quiet "$URL" "$old:refs/tags/$tag"
  if [ "$(git ls-remote "$URL" "refs/tags/$tag" | cut -f1)" != "$old" ]; then
    echo "tag $tag did not reach $URL; main left at $old" >&2
    exit 1
  fi
  echo "tagged the previous main $old as $tag"
fi
git -C "$repo" push --quiet --force "$URL" main
echo "greent-wasmtime-vendor main is now $new"
echo "move the submodule: git -C vendor/wasmtime-src fetch $URL main && git -C vendor/wasmtime-src checkout $new && git add vendor/wasmtime-src"
