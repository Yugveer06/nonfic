import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { after, test } from "node:test";
import { Dataset, hasReason, init, isNonficError, NonficError, Reason, reasonNames } from "nonfic-js";
import { initSync } from "../dist/wasm/nonfic_wasm.js";

const opened = [];
const open = (input) => {
  const dataset = new Dataset(input);
  opened.push(dataset);
  return dataset;
};
after(() => {
  for (const dataset of opened) {
    dataset.free();
  }
});

const cases = JSON.parse(
  readFileSync(new URL("../../../crates/nonfic-wasm/tests/fixtures/parity.json", import.meta.url), "utf8"),
);

// Written out here, apart from the package source, because callers depend on
// these exact values.
const BITS = {
  edge: 1,
  boundary: 2,
  gap: 4,
  change: 8,
  crossing: 16,
  peak: 32,
  requested: 64,
  extremum: 128,
  fill: 256,
};
const CAPITALIZED = {
  edge: "Edge",
  boundary: "Boundary",
  gap: "Gap",
  change: "Change",
  crossing: "Crossing",
  peak: "Peak",
  requested: "Requested",
  extremum: "Extremum",
  fill: "Fill",
};

function pairs(flat = []) {
  const result = [];
  for (let i = 0; i < flat.length; i += 2) result.push(flat.slice(i, i + 2));
  return result;
}

function optionsOf(request) {
  return {
    above: pairs(request.above),
    changes: request.changes,
    extrema: request.extrema,
    rows: request.rows,
    range: request.range?.length ? request.range : undefined,
    maxPoints: request.maxPoints ?? undefined,
    overflow: request.expand ? "expand" : "error",
  };
}

for (const fixture of cases) {
  test(fixture.name, () => {
    const run = () => {
      const dataset = open({
        x: fixture.x,
        series: fixture.series.map(({ values, interpolation }) => ({
          values: values.map((value) => value ?? NaN),
          interpolation,
        })),
      });
      return dataset.sample(optionsOf(fixture.request));
    };

    const { expected } = fixture;
    if (expected.error) {
      const { kind, ...fields } = expected.error;
      if (kind === "OddPairs") {
        assert.throws(run, (thrown) => isNonficError(thrown) && thrown.kind === "BadArgument");
        return;
      }
      assert.throws(run, (thrown) => {
        assert.ok(isNonficError(thrown));
        assert.ok(thrown instanceof NonficError);
        assert.deepEqual(thrown.details, { kind, ...fields });
        return true;
      });
      return;
    }

    const result = run();
    assert.deepEqual(Array.from(result.indices), expected.indices);
    assert.deepEqual(
      Array.from(result.reasons),
      expected.reasons.map((names) => names.reduce((all, name) => all | BITS[name], 0)),
    );
    assert.deepEqual(
      Array.from(result.reasons, reasonNames),
      expected.reasons.map((names) => names.map((name) => CAPITALIZED[name])),
    );
    assert.equal(result.protected, expected.protected);
    assert.equal(result.budgetExceeded, expected.budgetExceeded);
  });
}

test("reason constants are the documented bits", () => {
  assert.deepEqual(Reason, {
    Edge: 1,
    Boundary: 2,
    Gap: 4,
    Change: 8,
    Crossing: 16,
    Peak: 32,
    Requested: 64,
    Extremum: 128,
    Fill: 256,
    Other: 32768,
  });
  assert.ok(hasReason(48, Reason.Peak));
  assert.ok(!hasReason(48, Reason.Edge));
  assert.deepEqual(reasonNames(48), ["Crossing", "Peak"]);
  assert.deepEqual(reasonNames(0), []);
  assert.deepEqual(reasonNames(32768 | 1), ["Edge", "Other"]);
});

test("init is already done in Node and may be awaited any time", async () => {
  await init();
  await init();
  await init(Promise.resolve(undefined));
  const error = new Error("init failed");
  await assert.rejects(init(Promise.reject(error)), (thrown) => thrown === error);

  let resolvePending;
  const pending = new Promise((resolve) => {
    resolvePending = resolve;
  });
  let settled = false;
  const initPromise = init(pending).then(() => {
    settled = true;
  });

  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.equal(settled, false);

  const dataset = open({ x: [0, 1, 2], series: [] });
  assert.equal(dataset.rows, 3);
  assert.equal(dataset.seriesCount, 0);

  resolvePending(undefined);
  await initPromise;
  assert.equal(settled, true);
});

test("the selection is the Wasm result, not a copy", () => {
  const dataset = open({
    x: new Float64Array([0, 1, 2, 3, 4]),
    series: [{ values: new Float32Array([1, 3, 3, 3, 1]), interpolation: "linear" }],
  });
  const result = dataset.sample({ extrema: [0] });
  assert.ok(result.indices instanceof Uint32Array);
  assert.ok(result.reasons instanceof Uint16Array);
});

test("a dataset can be disposed with Symbol.dispose", () => {
  assert.equal(typeof Symbol.dispose, "symbol");
  const dataset = new Dataset({ x: [0, 1], series: [] });
  dataset[Symbol.dispose]();
  assert.throws(
    () => dataset.rows,
    (thrown) => isNonficError(thrown) && thrown.kind === "Freed",
  );
});

test("a freed dataset says so", () => {
  const dataset = new Dataset({ x: [0, 1], series: [] });
  dataset.free();
  dataset.free();
  for (const use of [() => dataset.sample(), () => dataset.rows, () => dataset.seriesCount]) {
    assert.throws(use, (thrown) => isNonficError(thrown) && thrown.kind === "Freed");
  }
});

test("bad input is named, not coerced", () => {
  const rejected = (run, kind, details = {}) =>
    assert.throws(run, (thrown) => {
      assert.ok(isNonficError(thrown), String(thrown));
      assert.deepEqual(thrown.details, { kind, ...details });
      return true;
    });
  const series = [{ values: [1, 2, 3], interpolation: "linear" }];

  rejected(() => new Dataset(null), "BadArgument");
  rejected(() => new Dataset({ x: [0], series: null }), "BadArgument");
  rejected(() => new Dataset({ x: [0], series: [null] }), "BadArgument", { position: 0 });
  rejected(() => new Dataset({ x: [0, null, 2], series: [] }), "BadArgument", { position: 1 });
  rejected(
    () => new Dataset({ x: [0, 1, 2], series: [{ values: [1, 2, 3], interpolation: "spline" }] }),
    "UnknownInterpolation",
    { value: "spline" },
  );
  rejected(
    () => new Dataset({ x: [0, 1, 2], series: [{ values: [1, 2, 3], interpolation: 1 }] }),
    "UnknownInterpolation",
    { value: "1" },
  );

  const dataset = open({ x: [0, 1, 2], series });
  rejected(() => dataset.sample(null), "BadArgument");
  rejected(() => dataset.sample(5), "BadArgument");
  rejected(() => dataset.sample([]), "BadArgument");
  rejected(() => dataset.sample({ overflow: "grow" }), "UnknownOption", { option: "overflow", value: "grow" });
  rejected(() => dataset.sample({ maxpoints: 3 }), "UnknownOption", { option: "maxpoints" });
  rejected(() => dataset.sample({ above: Array(1) }), "BadArgument", { position: 0 });
  const sparseAbove = [[0, 1]];
  sparseAbove.length = 2;
  rejected(() => dataset.sample({ above: sparseAbove }), "BadArgument", { position: 1 });
  rejected(() => dataset.sample({ above: [[0]] }), "BadArgument", { position: 0 });
  rejected(() => dataset.sample({ above: [null] }), "BadArgument", { position: 0 });
  for (const pair of [
    [null, 0],
    ["1", 0],
    [true, 0],
    [[], 0],
    [0, undefined],
    [0, 1, 2],
  ]) {
    rejected(() => dataset.sample({ above: [pair] }), "BadArgument", { position: 0 });
  }
  rejected(
    () =>
      dataset.sample({
        above: [
          [0, 1],
          ["0", 1],
        ],
      }),
    "BadArgument",
    { position: 1 },
  );
  rejected(() => dataset.sample({ above: "01" }), "BadArgument");
  rejected(() => dataset.sample({ above: { length: 1, 0: [0, 1] } }), "BadArgument");
  rejected(() => dataset.sample({ rows: [4294967296] }), "NotAnInteger", { value: 4294967296, position: 0 });
  rejected(() => dataset.sample({ rows: [-1] }), "NotAnInteger", { value: -1, position: 0 });
  rejected(() => dataset.sample({ maxPoints: 1.5 }), "NotAnInteger", { value: 1.5 });
  rejected(() => dataset.sample({ maxPoints: 0 }), "BudgetTooSmall", { required: 2, maxPoints: 0 });
  rejected(() => dataset.sample({ changes: [5] }), "UnknownSeries", { series: 5 });
  rejected(() => dataset.sample({ above: [[0, 7]] }), "UnknownSeries", { series: 7 });
  assert.deepEqual(Array.from(dataset.sample(undefined).indices), [0, 2]);
});

test("a failed construction frees what it built", () => {
  // The module is already initialised, so this returns its exports.
  const { memory } = initSync({ module: new Uint8Array() });
  const x = Float64Array.from({ length: 1_000_000 }, (_, row) => row);
  const failOnce = () =>
    assert.throws(
      () => new Dataset({ x, series: [{ values: x, interpolation: "spline" }] }),
      (thrown) => isNonficError(thrown) && thrown.kind === "UnknownInterpolation",
    );

  failOnce();
  const before = memory.buffer.byteLength;
  for (let attempt = 0; attempt < 200; attempt++) {
    failOnce();
  }
  const grown = memory.buffer.byteLength - before;
  // Each leaked builder would hold 8 MB, so a leak adds up to about 1.6 GB.
  assert.ok(grown < 16 * 1024 * 1024, `memory grew by ${grown} bytes`);
});

test("a dataset does not keep the arrays it was built from", () => {
  const x = new Float64Array([0, 1, 2]);
  const values = new Float64Array([1, 2, 3]);
  const dataset = open({ x, series: [{ values, interpolation: "stepAfter" }] });
  x.fill(NaN);
  values.fill(NaN);
  assert.deepEqual(Array.from(dataset.sample({ changes: [0] }).indices), [0, 1, 2]);
});
