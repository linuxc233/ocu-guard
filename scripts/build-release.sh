#!/usr/bin/env bash
set -euo pipefail

cd "$(dirname "$0")/.."

npm run build

cd src-tauri

if [ "${OCU_CLEAN_PROC_MACROS:-0}" = "1" ]; then
  for f in target/release/deps/*.dylib; do
    [ -e "$f" ] || continue
    h=$(basename "$f" .dylib)
    h=${h##*-}
    rm -f "$f" "target/release/deps/$(basename "$f" .dylib).d"
    rm -rf target/release/.fingerprint/*-"$h"
  done
fi

cargo build --bins --features tauri/custom-protocol --release -j 1

cd ..
npx tauri bundle --bundles dmg
npx tauri bundle --bundles app
