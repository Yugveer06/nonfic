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
