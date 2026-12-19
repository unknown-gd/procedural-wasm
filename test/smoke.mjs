import assert from "node:assert/strict";
import { readFileSync } from "node:fs";

const module = new WebAssembly.Module(
  readFileSync(new URL("../dist/procedural.wasm", import.meta.url)),
);
assert.deepEqual(WebAssembly.Module.imports(module), []);
const api = new WebAssembly.Instance(module).exports;
const view = new Float64Array(api.memory.buffer, api.output_ptr(), 1048576);
function run(name, ...args) {
  const n = api[name](...args);
  assert.ok(n >= 0 && n <= view.length);
  return view.slice(0, n);
}

// The Lua adapter passes the already mixed signed 32-bit seed.
const seed = 1764341076;
const samples = [
  [-0.046080759609338884, -0.81392783832386062],
  [-0.146484375, -0.28118250914849341],
  [0.25716145833333304, -0.042034246303417087],
  [null, -0.042034246303417087],
  [0.35169440608078595, -0.54661067526301399],
];
for (const [id, [height, density]] of samples.entries()) {
  const config = [seed, id, 0, 1, 1, 2, 0.5];
  if (height !== null)
    assert.ok(
      Math.abs(run("fill", ...config, -0.75, 2.25, 0, 1, 1, 1, 1)[0] - height) <
        1e-12,
    );
  assert.ok(
    Math.abs(
      run("fill", ...config, 1.75, -1.25, 4.125, 1, 1, 1, 0)[0] - density,
    ) < 1e-12,
  );
  for (const size of [0, 256, 4096, 65536, 256]) {
    const field = [seed, id, size, 4, 0.125, 2, 0.5];
    const full = run("fill", ...field, -4, 1, 0, 9, 3, 1, 1);
    for (let i = 0; i < full.length; i++) {
      const point = run(
        "fill",
        ...field,
        (i % 9) - 4,
        1 + Math.floor(i / 9),
        0,
        1,
        1,
        1,
        1,
      );
      assert.equal(point[0], full[i]);
    }
  }
}
// Reference values from the original module exercise seed wrapping and the cache.
const repeating = [
  -0.2587867357953136, 0.10588553599414549, -0.007229200383292056,
  -0.5014451443043579, -0.20138724679723788,
];
for (const [id, expected] of repeating.entries()) {
  const field = [-1, id, 256, 3, 0.125, 2, 0.5];
  assert.equal(run("fill", ...field, -4.25, 2, 0, 1, 1, 1, 1)[0], expected);
}
assert.deepEqual(
  [...run("scatter", -1, 1, 1, 0, -1, -1, 0, 1)],
  [
    -0.9129772682208568, -0.9394653982017189, -0.42779313726350665,
    0.18149913707748055,
  ],
);

for (const [count, size, distance] of [
  [16, 4, 0],
  [1, 1, 0],
  [1, 1, 1.5],
]) {
  const args = [seed, count, size, distance];
  const whole = run("scatter", ...args, -8, -8, 8, 8);
  const left = run("scatter", ...args, -8, -8, 0, 8);
  const right = run("scatter", ...args, 0, -8, 8, 8);
  assert.deepEqual([...whole], [...left, ...right]);
  assert.ok(whole.length > 10);
  if (!distance) assert.equal(whole.length, 512);
}
assert.equal(api.scatter(seed, 1, 1, 0, -1e9, -1e9, 1e9, 1e9), -1);
assert.equal(api.fill(seed, 0, 300, 1, 1, 2, 0.5, 0, 0, 0, 1, 1, 1, 0), -1);
assert.equal(
  api.fill(seed, 0, 0, 1, 1, 2, 0.5, 0, 0, 0, 65536, 65536, 65536, 0),
  -1,
);
assert.equal(api.fill(seed, 0, 0, 1, 1, 2, 0.5, 1e16, 0, 0, 1, 1, 1, 0), -2);
// Reference pairs from the native fastnoise-lite 1.1.1 crate with f64 inputs.
const fast = [
  [-0.5971683859825134, -0.05768086761236191],
  [-0.38307490944862366, -0.15913636982440948],
  [-0.8855733871459961, -0.6371694207191467],
  [-0.18971407413482666, -0.005254643969237804],
  [0.03551415354013443, 0.003958940505981445],
  [0.034681811928749084, 0.015510743483901024],
];
for (const [index, [height, density]] of fast.entries()) {
  const field = [-71, index + 5, 0, 4, 0.125, 2.1, 0.45];
  assert.equal(run("fill", ...field, -4.25, 2, 0, 3, 2, 1, 1)[0], height);
  const volume = run("fill", ...field, -4.25, 2, -1, 3, 2, 2, 0);
  assert.equal(volume[0], density);
  assert.equal(volume[11], run("fill", ...field, -2.25, 3, 0, 1, 1, 1, 0)[0]);
}
assert.equal(api.fill(42, 5, 256, 1, 1, 2, 0.5, 0, 0, 0, 1, 1, 1, 0), -1);
assert.equal(api.fill(42, 5, 0, 1, 1, 2, 0.5, 1e16, 0, 0, 1, 1, 1, 0), -1);
assert.equal(api.fastnoise_grid, undefined);
console.log("Procedural Wasm smoke tests passed");
