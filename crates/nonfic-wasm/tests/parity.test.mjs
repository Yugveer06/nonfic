import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { test } from "node:test";
import vm from "node:vm";

const require = createRequire(import.meta.url);
const { DatasetBuilder } = require("../../../target/nonfic-wasm-node/nonfic_wasm.js");
const cases = JSON.parse(readFileSync(new URL("./fixtures/parity.json", import.meta.url), "utf8"));

// Written out here, apart from the Rust code, because callers depend on these
// exact values.
const REASON_BITS = {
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
const INTERPOLATION = { linear: 0, stepAfter: 1 };

function bits(names) {
  return names.reduce((all, name) => {
    assert.ok(name in REASON_BITS, `unknown reason ${name}`);
    return all | REASON_BITS[name];
  }, 0);
}

function build(fixture) {
  const builder = new DatasetBuilder(new Float64Array(fixture.x));
  for (const { values, interpolation } of fixture.series) {
    builder.addSeries(new Float64Array(values.map((value) => value ?? NaN)), INTERPOLATION[interpolation]);
  }
  return builder.build();
}

function sample(dataset, request) {
  return dataset.sample(
    new Uint32Array(request.above ?? []),
    new Uint32Array(request.changes ?? []),
    new Uint32Array(request.extrema ?? []),
    new Uint32Array(request.rows ?? []),
    new Float64Array(request.range ?? []),
    request.maxPoints ?? undefined,
    request.expand ?? false,
  );
}

function plainSample(dataset, request) {
  return dataset.sample(
    request.above ?? [],
    request.changes ?? [],
    request.extrema ?? [],
    request.rows ?? [],
    request.range ?? [],
    request.maxPoints,
    request.expand ?? false,
  );
}

function checkError(thrown, expected) {
  assert.equal(thrown.name, "NonficError");
  assert.equal(thrown.kind, expected.kind);
  const { kind, ...fields } = expected;
  const actual = {};
  for (const name of Object.keys(thrown)) {
    if (name !== "kind" && name !== "name") actual[name] = thrown[name];
  }
  assert.deepEqual(actual, fields);
}

for (const fixture of cases) {
  test(fixture.name, () => {
    const run = () => {
      const dataset = build(fixture);
      try {
        return sample(dataset, fixture.request);
      } finally {
        dataset.free();
      }
    };

    if (fixture.expected.error) {
      assert.throws(run, (thrown) => {
        checkError(thrown, fixture.expected.error);
        return true;
      });
      return;
    }

    const result = run();
    assert.ok(result.indices instanceof Uint32Array);
    assert.ok(result.reasons instanceof Uint16Array);
    assert.deepEqual(Array.from(result.indices), fixture.expected.indices);
    assert.deepEqual(Array.from(result.reasons), fixture.expected.reasons.map(bits));
    assert.equal(result.protected, fixture.expected.protected);
    assert.equal(result.budgetExceeded, fixture.expected.budgetExceeded);
  });
}

function small(addSeries) {
  const builder = new DatasetBuilder([0, 1, 2, 3, 4]);
  addSeries(builder);
  return builder.build();
}

test("one dataset answers many samples and reports its shape", () => {
  const dataset = small((builder) => builder.addSeries(new Float64Array([1, 3, 3, 3, 1]), 0));
  try {
    assert.equal(dataset.rows, 5);
    assert.equal(dataset.seriesCount, 1);
    const whole = sample(dataset, { extrema: [0] });
    const again = sample(dataset, { extrema: [0] });
    assert.deepEqual(Array.from(whole.indices), Array.from(again.indices));
    assert.deepEqual(Array.from(sample(dataset, { range: [1, 3] }).indices), [1, 3]);
  } finally {
    dataset.free();
  }
});

test("any array of numbers is accepted as a column, from any realm", () => {
  const values = [1, 3, 3, 3, 1];
  const foreign = vm.runInNewContext("new Float64Array([1, 3, 3, 3, 1])");
  assert.ok(!(foreign instanceof Float64Array));
  const inputs = {
    Float64Array: new Float64Array(values),
    "number[]": values,
    Float32Array: new Float32Array(values),
    "another realm": foreign,
  };
  let expected;
  for (const [name, column] of Object.entries(inputs)) {
    const dataset = small((builder) => builder.addSeries(column, 0));
    try {
      const result = Array.from(plainSample(dataset, { extrema: [0], maxPoints: 4 }).indices);
      expected ??= result;
      assert.deepEqual(result, expected, name);
    } finally {
      dataset.free();
    }
  }
  assert.ok(expected.length > 0);
});

test("whole-number arguments are checked, not wrapped", () => {
  const dataset = small((builder) => builder.addSeries([1, 3, 3, 3, 1], 0));
  try {
    const bad = (request, position) =>
      assert.throws(
        () => plainSample(dataset, request),
        (thrown) => {
          assert.equal(thrown.kind, "NotAnInteger");
          if (position !== undefined) assert.equal(thrown.position, position);
          return true;
        },
      );
    bad({ rows: [4294967297] }, 0);
    bad({ rows: [1, 4294967296] }, 1);
    bad({ rows: [1.5] }, 0);
    bad({ changes: [NaN] }, 0);
    bad({ extrema: [-1] }, 0);
    bad({ above: [0, 1.5] }, 1);
    bad({ maxPoints: 4294967296 });
    bad({ maxPoints: -1 });
    bad({ maxPoints: NaN });
    bad({ maxPoints: 2.5 });

    assert.throws(
      () => plainSample(dataset, { rows: [4294967295] }),
      (thrown) => thrown.kind === "RowOutOfRange" && thrown.row === 4294967295,
    );
    assert.deepEqual(Array.from(plainSample(dataset, { rows: [2], maxPoints: 3 }).indices), [0, 2, 4]);
    assert.throws(
      () => plainSample(dataset, { maxPoints: 0 }),
      (thrown) => thrown.kind === "BudgetTooSmall",
    );
  } finally {
    dataset.free();
  }
});

test("only 0 and 1 are interpolations", () => {
  const builder = new DatasetBuilder([0, 1]);
  try {
    for (const code of [256, 2, -1, 0.5, NaN]) {
      assert.throws(
        () => builder.addSeries([1, 2], code),
        (thrown) => thrown.kind === "UnknownInterpolation",
        String(code),
      );
    }
    builder.addSeries([1, 2], 0);
    builder.addSeries([1, 2], 1);
  } finally {
    builder.free();
  }
});

test("the failing series is named when the dataset is built", () => {
  const builder = new DatasetBuilder([0, 1, 2]);
  builder.addSeries([1, 2, 3], 0);
  builder.addSeries([1, Infinity, 3], 0);
  assert.throws(
    () => builder.build(),
    (thrown) => thrown.kind === "InfiniteValue" && thrown.series === 1 && thrown.row === 1,
  );
});

test("entries that are not numbers are rejected instead of coerced", () => {
  const rejected = (run, argument) =>
    assert.throws(run, (thrown) => {
      assert.equal(thrown.name, "NonficError");
      assert.equal(thrown.kind, "BadArgument");
      assert.match(thrown.message, new RegExp(`^${argument}`));
      return true;
    });

  rejected(() => new DatasetBuilder([0, null, 2]), "x");
  rejected(() => new DatasetBuilder("012"), "x");
  rejected(() => new DatasetBuilder(new BigInt64Array(3)), "x");
  rejected(() => new DatasetBuilder(new DataView(new ArrayBuffer(8))), "x");
  rejected(() => new DatasetBuilder({ length: 3, 0: 0, 1: 1, 2: 2 }), "x");

  const builder = new DatasetBuilder([0, 1, 2]);
  try {
    for (const column of [
      [5, null, 5],
      [5, undefined, 5],
      [5, "5", 5],
      [5, true, 5],
      Object.assign(Array(3), { 0: 5, 2: 5 }),
    ]) {
      assert.throws(
        () => builder.addSeries(column, 0),
        (thrown) => thrown.kind === "BadArgument" && thrown.position === 1,
      );
    }
    for (const code of [null, undefined, "1", true]) {
      assert.throws(
        () => builder.addSeries([1, 2, 3], code),
        (thrown) => thrown.kind === "BadArgument",
        String(code),
      );
    }
  } finally {
    builder.free();
  }

  const dataset = small((builder) => builder.addSeries([1, 3, 3, 3, 1], 0));
  try {
    const call = (overrides) => {
      const args = {
        above: [],
        changes: [],
        extrema: [],
        rows: [],
        range: [],
        maxPoints: undefined,
        expand: false,
        ...overrides,
      };
      return () =>
        dataset.sample(args.above, args.changes, args.extrema, args.rows, args.range, args.maxPoints, args.expand);
    };
    rejected(call({ rows: [null] }), "rows");
    rejected(call({ changes: ["0"] }), "changes");
    rejected(call({ range: [1, "3"] }), "range");
    rejected(call({ maxPoints: "4" }), "maxPoints");
    rejected(call({ expand: 1 }), "expand");
    rejected(call({ expand: undefined }), "expand");
    assert.ok(call({ maxPoints: null })().indices.length > 0);
  } finally {
    dataset.free();
  }
});

test("NaN in a plain array is a missing value, and the gap is kept", () => {
  for (const column of [[5, NaN, 5], new Float64Array([5, NaN, 5]), new Float32Array([5, NaN, 5])]) {
    const builder = new DatasetBuilder([0, 1, 2]);
    builder.addSeries(column, 0);
    const dataset = builder.build();
    try {
      const result = plainSample(dataset, {});
      assert.deepEqual(Array.from(result.indices), [0, 1, 2]);
      assert.deepEqual(Array.from(result.reasons), [1 | 4, 4, 1 | 4]);
    } finally {
      dataset.free();
    }
  }
});
