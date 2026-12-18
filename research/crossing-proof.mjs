// Run with node crossing-proof.mjs. No dependencies.
import assert from "node:assert/strict";

// For five equally spaced readings and three output points, LTTB
// chooses the largest triangle with the two endpoints as its base.
function pivot(y) {
  const areas = [1, 2, 3].map((i) => Math.abs(4 * (y[i] - y[0]) - i * (y[4] - y[0])));
  return 1 + areas.indexOf(Math.max(...areas)); // earliest wins ties
}

// Compare integer fractions so rounding can't turn a touch into a crossing.
function value(y, middle, t) {
  const [l, r] = t <= middle ? [0, middle] : [middle, 4];
  return [y[l] * (r - t) + y[r] * (t - l), r - l];
}

function reverses(a, b, i, j) {
  // The difference is linear between consecutive knots. Both endpoints
  // already satisfy a < b, so only the interior knots need testing.
  return [i, j].some((t) => {
    const [u, v] = value(a, i, t);
    const [w, z] = value(b, j, t);
    return u * z > w * v;
  });
}

const a = [0, 6, 1, 9, 9],
  b = [3, 8, 3, 11, 11];
assert.deepEqual([pivot(a), pivot(b)], [1, 2]);
assert(reverses(a, b, 1, 2));
const pairs = [];
for (let lo = 0; lo < 5; lo++) for (let hi = lo + 1; hi < 5; hi++) pairs.push([lo, hi]);

let independent = 0,
  shared = 0;
const cases = pairs.length ** 5;
for (let code = 0; code < cases; code++) {
  const rows = Array.from({ length: 5 }, (_, i) => pairs[Math.floor(code / pairs.length ** i) % pairs.length]);
  const x = rows.map((row) => row[0]),
    y = rows.map((row) => row[1]);
  if (reverses(x, y, pivot(x), pivot(y))) independent++;
  if ([1, 2, 3].some((i) => reverses(x, y, i, i))) shared++;
}
console.log({ cases, independent, shared });
assert.deepEqual([cases, independent, shared], [100000, 7672, 0]);
