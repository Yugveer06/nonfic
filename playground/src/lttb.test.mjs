import assert from "node:assert/strict";
import { test } from "node:test";
import { lttb } from "./lttb.ts";

const x = [0, 1, 2, 3, 4];

test("reproduces the research case: A keeps row 1 and B keeps row 2", () => {
  assert.deepEqual(lttb(x, [0, 6, 1, 9, 9], 0, 5, 3), [0, 1, 4]);
  assert.deepEqual(lttb(x, [3, 8, 3, 11, 11], 0, 5, 3), [0, 2, 4]);
});

test("keeps every row with a value when they fit", () => {
  assert.deepEqual(lttb(x, [1, Number.NaN, 3, 4, 5], 0, 5, 4), [0, 2, 3, 4]);
});

test("never picks a missing row", () => {
  assert.deepEqual(lttb(x, [0, Number.NaN, 9, 1, 0], 0, 5, 3), [0, 2, 4]);
});

test("stays inside the range", () => {
  assert.deepEqual(lttb(x, [0, 6, 1, 9, 9], 1, 4, 2), [1, 3]);
});
