import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { after, test } from "node:test";
import { Dataset, init, isNonficError, NonficError } from "../dist/index.js";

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

const wasmUrl = new URL("../dist/wasm/nonfic_wasm_bg.wasm", import.meta.url);

test("the browser entry asks for init before it will build a dataset", async () => {
  assert.throws(
    () => new Dataset({ x: [0, 1], series: [] }),
    (thrown) => isNonficError(thrown) && thrown.kind === "NotInitialized",
  );

  await Promise.all([init(await readFile(wasmUrl)), init(await readFile(wasmUrl))]);
  await init();

  const dataset = open({ x: [0, 1, 2], series: [] });
  assert.equal(dataset.rows, 3);
});

test("a NonficError from another copy of the package is still recognised", () => {
  const foreign = new Error("budget");
  foreign.name = "NonficError";
  foreign.details = { kind: "BudgetTooSmall", required: 2, maxPoints: 1 };
  assert.ok(isNonficError(foreign));
  assert.ok(!(foreign instanceof NonficError));
  assert.ok(!isNonficError(new Error("other")));
  assert.ok(!isNonficError(null));
});
