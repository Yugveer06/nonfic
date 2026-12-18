import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { test } from "node:test";
import { Dataset, init } from "../dist/index.js";

test("init rejects when given a rejected promise and loads from a promised URL", async () => {
  const error = new Error("init failed");
  await assert.rejects(init(Promise.reject(error)), (thrown) => thrown === error);

  const bytes = await readFile(new URL("../dist/wasm/nonfic_wasm_bg.wasm", import.meta.url));
  const requested = [];
  const server = createServer((request, response) => {
    requested.push(request.url);
    response.setHeader("content-type", "application/wasm");
    response.end(bytes);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  try {
    const { port } = server.address();
    await init(Promise.resolve(new URL(`http://127.0.0.1:${port}/nonfic_wasm_bg.wasm`)));
    assert.deepEqual(requested, ["/nonfic_wasm_bg.wasm"]);

    const dataset = new Dataset({ x: [0, 1, 2], series: [] });
    assert.equal(dataset.rows, 3);
    dataset.free();
  } finally {
    server.close();
  }
});

test("after load, init awaits any promise passed to it while Dataset works", async () => {
  await init(readFile(new URL("../dist/wasm/nonfic_wasm_bg.wasm", import.meta.url)));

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

  const dataset = new Dataset({ x: [0, 1, 2], series: [{ values: [1, 3, 2], interpolation: "linear" }] });
  const selection = dataset.sample({ extrema: [0] });
  assert.deepEqual(Array.from(selection.indices), [0, 1, 2]);
  dataset.free();

  resolvePending(new Uint8Array());
  await initPromise;
  assert.equal(settled, true);

  const error = new Error("post-init failed");
  await assert.rejects(init(Promise.reject(error)), (thrown) => thrown === error);
  await init();
});
