#!/usr/bin/env sh
set -eu

cd "$(dirname "$0")/.."
mkdir -p dist

zig=${ZIG:-zig}
cargo build --locked --target-dir target --release --target wasm32v1-none

# LTO produces one object. Exclude the archive's bundled compiler builtins
# because Zig supplies its own and only the checked C entry points are public.
archive=target/wasm32v1-none/release/libprocedural.a
object=$("$zig" ar t "$archive" | grep '^procedural-.*\.o$')

"$zig" ar p "$archive" "$object" > target/fastnoise.o
"$zig" cc -target wasm32-freestanding -mcpu=mvp -O3 -ffp-contract=off \
    -Wall -Wextra -Werror -nostdlib -Wl,--no-entry -Wl,--export-memory -Wl,--strip-all \
    src/procedural.c target/fastnoise.o -o dist/procedural.wasm
