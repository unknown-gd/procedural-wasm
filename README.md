# procedural

A standalone WebAssembly worklet for Dreamwork's seeded noise grids and 2D scatter batches. Each pooled instance owns its output buffer and caches the last permutation. The Rust module targets WebAssembly MVP with no runtime imports, SIMD, filesystem or JavaScript dependencies.

## Build and test

With Nix flakes enabled, build and test the module in one command.

```sh
nix build
# Output is result/procedural.wasm
```

For local development, the flake provides Rust 1.88.0, rustfmt, the `wasm32v1-none` target and Node.js 22. Node only runs the Wasm smoke tests.

```sh
nix develop
cargo fmt --check
scripts/build.sh
node test/smoke.mjs
```

Without Nix, install Node.js 22 and use rustup.

```sh
rustup toolchain install 1.88.0 --profile minimal --target wasm32v1-none
RUSTUP_TOOLCHAIN=1.88.0 scripts/build.sh
node test/smoke.mjs
```

The build script copies Cargo's release artifact to `dist/procedural.wasm`.

## FastNoise Lite

Use the Rust [FastNoise Lite crate](https://docs.rs/fastnoise-lite/1.1.1/fastnoise_lite/) through the same pooled worklet. Each instance takes a signed 32-bit seed. Available algorithms are `openSimplex2` (default), `openSimplex2S`, `cellular`, `perlin`, `valueCubic` and `value`.

```lua
local std = dreamwork.std
local terrain = std.math.FastNoiseLite( 42, {
    algorithm = "openSimplex2S",
    frequency = 0.005,
    octaves = 6,
    lacunarity = 2,
    persistence = 0.5
} )

std.futures.run( function()
    local heights = terrain:fill2DAsync( 0, 0, 64, 64 )
    local density = terrain:fill3DAsync( 0, 0, 0, 32, 32, 32 )
end )
```

Multiple octaves enable fBm. The crate accepts double-precision coordinates and produces single-precision noise values, stored in the same double buffers as Dreamwork noise. Save the generator name with the world settings. FastNoise Lite uses different seeded fields and does not support `permutationSize`. Its methods raise an error if Wasm is unavailable or a job exceeds 1,048,576 samples, so a missing module cannot silently change terrain.

## GitHub builds

The CI workflow runs on pushes to main or master, pull requests and manual dispatch. It checks formatting, builds the Rust module with locked dependencies, tests the final binary and uploads it for 14 days. Successful push and manual runs publish `procedural.wasm` and `SHA256SUMS` under the seven-character commit SHA. Pull requests have read-only permissions and skip publishing.

## ABI

- `fill(seed, algorithm, size, octaves, frequency, lacunarity, persistence, x, y, z, width, height, depth, flat)` writes samples with x varying fastest. Algorithm IDs 0 through 4 select value, Perlin, Simplex, Simplex 2D and cellular. A flat job uses z = 0 and depth = 1. Size 0 selects coordinate hashing. Powers of two from 256 through 65536 select the repeating lattice.
- `scatter(seed, candidates, size, distance, left, bottom, right, top)` writes interleaved x and y coordinates in Lua traversal order. Dreamwork derives the candidates per cell, world cell size and minimum distance in cell units from the scatter options.
- IDs 5 through 10 select OpenSimplex2, OpenSimplex2S, Cellular, Perlin, ValueCubic and Value from FastNoise Lite. These IDs require size zero and an unmixed signed seed. IDs 0 through 4 and scatter use the seed already mixed by Lua. Seeds, IDs, table size, octaves, dimensions, flat and candidates use i32. Other inputs use f64.
- The return value is the number of doubles written, -1 for invalid arguments or capacity overflow, or -2 to request Lua handling for extreme coordinates. Read that many little-endian doubles from `output_ptr()` before starting another job on the instance.
- Each instance reserves about 10 MiB including an 8 MiB result buffer. Lua handles jobs beyond 1,048,576 grid samples or 524,288 scatter candidates. Split large regions into tiles to stay on the worker.
