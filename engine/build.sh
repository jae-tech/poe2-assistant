#!/usr/bin/env bash
# Collects Path of Building 2, LuaJIT and the Korean word list into
# target/engine/<platform>. None of it is kept in this repository.
#
#   engine/build.sh            for this machine (Linux, or Windows with Git Bash and MinGW)
#   engine/build.sh windows    for Windows, from Linux with MinGW-w64
set -euo pipefail
cd "$(dirname "$0")/.."
root=$PWD
source engine/versions.env

case "$(uname -s)" in MINGW* | MSYS*) host=windows ;; *) host=linux ;; esac
platform=${1:-$host}
src=$root/target/engine-src
out=$root/target/engine/$platform
mkdir -p "$src"

# fetch <folder> <repository> <commit or tag> [paths...]
fetch() {
  local dir=$src/$1 repo=$2 ref=$3
  shift 3
  if [ "$(cat "$dir/.fetched" 2>/dev/null)" = "$ref $*" ]; then return; fi
  rm -rf "$dir"
  git init -q "$dir"
  git -C "$dir" config core.autocrlf false
  # Git Bash would turn a leading slash into a Windows path.
  if [ $# -gt 0 ]; then (cd "$dir" && MSYS_NO_PATHCONV=1 git sparse-checkout set --no-cone "$@"); fi
  git -C "$dir" fetch -q --depth 1 --filter=blob:none "$repo" "$ref"
  # The blobs left out above are fetched from here during the checkout.
  git -C "$dir" remote add origin "$repo"
  git -C "$dir" config remote.origin.promisor true
  git -C "$dir" config remote.origin.partialclonefilter blob:none
  git -C "$dir" -c advice.detachedHead=false checkout -q FETCH_HEAD
  echo "$ref $*" >"$dir/.fetched"
}

fetch pob "$POB_REPO" "$POB_COMMIT" '/src/*.lua' '/src/Classes/' '/src/Modules/' '/src/Data/' \
  '/src/TreeData/1_0/*.lua' '/src/TreeData/legion/' '/runtime/lua/' '/LICENSE.md' '/changelog.txt' '/help.txt' '/manifest.xml'
fetch luajit "$LUAJIT_REPO" "$LUAJIT_COMMIT"
fetch luautf8 "$UTF8_REPO" "$UTF8_TAG"
fetch words "$WORDS_REPO" "$WORDS_COMMIT" '/LICENSE' '/renderer/public/data/ko/*.ndjson'

rm -rf "$out"
mkdir -p "$out/words" "$out/licenses"

lua=$src/luajit-$platform
rm -rf "$lua"
cp -r "$src/luajit" "$lua"
make=make
command -v make >/dev/null || make=mingw32-make
if [ "$platform" = windows ]; then
  cross=
  if [ "$host" = linux ]; then
    cross=x86_64-w64-mingw32-
    "$make" -C "$lua/src" -j4 HOST_CC="gcc -m64" CROSS=$cross TARGET_SYS=Windows >"$src/luajit.log" 2>&1
  else
    "$make" -C "$lua/src" -j4 >"$src/luajit.log" 2>&1
  fi
  cp "$lua/src/luajit.exe" "$lua/src/lua51.dll" "$out/"
  ${cross}gcc -O2 -shared -static-libgcc -DLUA_BUILD_AS_DLL -I"$lua/src" -o "$out/lua-utf8.dll" "$src/luautf8/lutf8lib.c" "$out/lua51.dll"
else
  "$make" -C "$lua" -j4 >"$src/luajit.log" 2>&1
  cp "$lua/src/luajit" "$out/"
  gcc -O2 -shared -fPIC -I"$lua/src" -o "$out/lua-utf8.so" "$src/luautf8/lutf8lib.c"
fi

cp -r "$src/pob/src" "$out/pob"
cp -r "$src/pob/runtime/lua" "$out/lua"
cp "$src/pob/changelog.txt" "$src/pob/help.txt" "$src/pob/manifest.xml" "$out/pob/"
cp engine/server.lua "$out/pob/"
cp engine/base64.lua "$out/lua/"
cp "$src"/words/renderer/public/data/ko/{stats,items}.ndjson "$out/words/"
cp "$src/pob/LICENSE.md" "$out/licenses/PathOfBuilding-PoE2.md"
cp "$src/luajit/COPYRIGHT" "$out/licenses/LuaJIT.txt"
cp "$src/luautf8/LICENSE" "$out/licenses/luautf8.txt"
cp "$src/words/LICENSE" "$out/licenses/Exiled-Exchange-2.txt"
cp crates/loot-filter/data/NEVERSINK-LICENSE.txt "$out/licenses/NeverSink-Filter.txt"
echo "$out"
