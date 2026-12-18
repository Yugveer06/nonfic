// Local timing of the Wasm build, mirroring crates/nonfic/benches/sample.rs.
// Not run in CI. Build first with `bash scripts/check.sh`, then:
//   node crates/nonfic-wasm/bench/bench.mjs
import { createRequire } from "node:module";
import { performance } from "node:perf_hooks";

const require = createRequire(import.meta.url);
const { DatasetBuilder } = require("../../../target/nonfic-wasm-node/nonfic_wasm.js");

const SIZES = [10_000, 100_000, 500_000];
const BUDGET = 1_200;

// The same 64-bit generator as benches/sample.rs, so noisy inputs match.
let seed = 0x5eedn;
const MASK = (1n << 64n) - 1n;
function random() {
  seed = (seed * 6364136223846793005n + 1442695040888963407n) & MASK;
  return Number(seed >> 11n) / 2 ** 53;
}

function route(rows, shape) {
  seed = 0x5eedn;
  const x = new Float64Array(rows);
  const limit = new Float64Array(rows);
  const speed = new Float64Array(rows);
  for (let row = 0; row < rows; row++) {
    x[row] = row;
    limit[row] = 60 + 20 * (Math.floor((row * 8) / rows) % 4);
    const wave = 70 + 20 * Math.sin((row / rows) * 12 * Math.PI);
    speed[row] =
      shape === "smooth"
        ? wave
        : shape === "noisy"
          ? wave + 6 * (random() - 0.5)
          : limit[row] + (row % 4 < 2 ? -0.1 : 0.1);
  }
  return { x, speed, limit };
}

function median(run, repeats) {
  const times = [];
  for (let i = 0; i < repeats; i++) {
    const start = performance.now();
    run();
    times.push(performance.now() - start);
  }
  times.sort((a, b) => a - b);
  return times[Math.floor(times.length / 2)];
}

const empty = new Float64Array();
const none = new Float64Array();
const sample = (dataset, range) =>
  dataset.sample(new Float64Array([0, 1]), new Float64Array([1]), new Float64Array([0]), empty, range, BUDGET, true);

const rows = [];
for (const size of SIZES) {
  for (const shape of ["smooth", "noisy", "event_dense"]) {
    const data = route(size, shape);
    const build = () => {
      const builder = new DatasetBuilder(data.x);
      builder.addSeries(data.speed, 0);
      builder.addSeries(data.limit, 1);
      return builder.build();
    };
    const dataset = build();
    const repeats = size >= 500_000 ? 7 : 15;
    const record = { rows: size, shape };
    if (shape === "noisy") {
      record.construct_ms = median(() => build().free(), repeats);
    }
    const probe = sample(dataset, none);
    record.kept = probe.indices.length;
    record.protected = probe.protected;
    record.sample_ms = median(() => sample(dataset, none), repeats);
    if (shape === "noisy" && size === 500_000) {
      const width = size / 10;
      const windows = Array.from({ length: 20 }, (_, step) => {
        const start = (step * (size - width)) / 19;
        return new Float64Array([start, start + width]);
      });
      let next = 0;
      record.viewport_ms = median(() => sample(dataset, windows[next++ % windows.length]), 20);
    }
    dataset.free();
    rows.push(record);
  }
}
const fmt = (value) => (value === undefined ? "" : value.toFixed(3));
console.log("rows\tshape\tkept\tprotected\tconstruct_ms\tsample_ms\tviewport_ms");
for (const r of rows) {
  console.log(
    [r.rows, r.shape, r.kept, r.protected, fmt(r.construct_ms), fmt(r.sample_ms), fmt(r.viewport_ms)].join("\t"),
  );
}
