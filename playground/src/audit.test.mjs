import assert from "node:assert/strict";
import { test } from "node:test";
import { bridgedGaps, drawnValues, misreadEvents } from "./audit.ts";

const x = [0, 1, 2, 3, 4];
const all = [0, 1, 2, 3, 4];
const linear = (values, rows) => ({ values, drawn: drawnValues(x, values, "linear", rows) });
const step = (values, rows) => ({ values, drawn: drawnValues(x, values, "stepAfter", rows) });
const misread = (upper, lower) => misreadEvents(upper.values, lower.values, upper.drawn, lower.drawn);

test("independent LTTB on the research case invents A above B on rows 1 to 3", () => {
  const a = [0, 6, 1, 9, 9];
  const b = [3, 8, 3, 11, 11];
  assert.deepEqual(misread(linear(a, [0, 1, 4]), linear(b, [0, 2, 4])), [
    { kind: "invented", first: 1, end: 4, lost: false },
  ]);
  assert.deepEqual(misread(linear(a, [0, 4]), linear(b, [0, 4])), []);
});

test("dropping the only row above the limit misses the event", () => {
  assert.deepEqual(misread(linear([70, 75, 92, 75, 70], [0, 1, 3, 4]), step([80, 80, 80, 80, 80], [0, 4])), [
    { kind: "missed", first: 2, end: 3, lost: true },
  ]);
});

test("an event drawn one row short or long is shifted, not missed or invented", () => {
  const limit = step([80, 80, 80, 80, 80], all);
  assert.deepEqual(misread(linear([75, 90, 90, 70, 70], [0, 2, 3, 4]), limit), []);
  assert.deepEqual(misread(linear([40, 90, 90, 70, 70], [0, 2, 3, 4]), limit), [
    { kind: "shifted", first: 1, end: 2, lost: true },
  ]);
  assert.deepEqual(misread(linear([70, 70, 100, 70, 70], [0, 2, 3, 4]), limit), [
    { kind: "shifted", first: 1, end: 2, lost: false },
  ]);
});

test("a limit held past its next change invents an event", () => {
  assert.deepEqual(misread(linear([70, 50, 50, 70, 70], all), step([100, 60, 60, 100, 100], [0, 1, 4])), [
    { kind: "invented", first: 3, end: 4, lost: false },
  ]);
});

test("rows with a missing value are not judged", () => {
  assert.deepEqual(misread(linear([70, Number.NaN, 70, 70, 70], [0, 2, 3, 4]), step([60, 60, 80, 80, 80], all)), []);
});

test("a line drawn across missing rows is a bridged gap, a broken one is not", () => {
  const speed = [70, Number.NaN, Number.NaN, 70, 70];
  assert.deepEqual(bridgedGaps(speed, linear(speed, [0, 3, 4]).drawn), [
    { kind: "bridged", first: 1, end: 3, lost: false },
  ]);
  assert.deepEqual(bridgedGaps(speed, linear(speed, [0, 1, 3, 4]).drawn), []);
});

test("a step holds its value until the next drawn row and stops at the last one", () => {
  assert.deepEqual([...step([0, 5, 10, 15, 20], [1, 3]).drawn], [Number.NaN, 5, 5, 15, Number.NaN]);
  assert.deepEqual([...linear([0, 5, 10, 15, 20], [0, 4]).drawn], [0, 5, 10, 15, 20]);
  assert.deepEqual([...step([0, 5, Number.NaN, 15, 20], [0, 2, 4]).drawn], [0, Number.NaN, Number.NaN, Number.NaN, 20]);
});
