import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

const packageDir = fileURLToPath(new URL("..", import.meta.url));
const npm = process.platform === "win32" ? "npm.cmd" : "npm";
const run = (args, cwd) => execFileSync(npm, args, { cwd, encoding: "utf8", shell: process.platform === "win32" });

test("the packed tarball installs and runs from a clean directory", () => {
  const scratch = mkdtempSync(join(tmpdir(), "nonfic-install-"));
  try {
    run(["pack", "--ignore-scripts", "--pack-destination", scratch], packageDir);
    const tarball = readdirSync(scratch).find((name) => name.endsWith(".tgz"));
    assert.ok(tarball, "npm pack made no tarball");

    const consumer = join(scratch, "consumer");
    execFileSync(process.execPath, ["-e", `require("fs").mkdirSync(${JSON.stringify(consumer)})`]);
    writeFileSync(join(consumer, "package.json"), JSON.stringify({ name: "consumer", private: true, type: "module" }));
    run(["install", "--ignore-scripts", "--no-audit", "--no-fund", join(scratch, tarball)], consumer);

    writeFileSync(
      join(consumer, "check.mjs"),
      `import { Dataset } from "nonfic-js";
const dataset = new Dataset({ x: [0, 1, 2, 3, 4, 5, 6], series: [
  { values: [60, 65, 70, 90, 70, 65, 60], interpolation: "linear" },
  { values: [80, 80, 80, 80, 80, 80, 80], interpolation: "stepAfter" },
] });
console.log(JSON.stringify(Array.from(dataset.sample({ above: [[0, 1]] }).indices)));
dataset.free();
`,
    );
    const output = execFileSync(process.execPath, ["check.mjs"], { cwd: consumer, encoding: "utf8" });
    assert.equal(output.trim(), "[0,2,3,4,6]");

    writeFileSync(
      join(consumer, "check.cjs"),
      `const { Dataset } = require("nonfic-js");
const dataset = new Dataset({ x: [0, 1, 2], series: [] });
console.log(dataset.rows);
dataset.free();
`,
    );
    const required = execFileSync(process.execPath, ["check.cjs"], {
      cwd: consumer,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    });
    assert.equal(required.trim(), "3");

    writeFileSync(
      join(consumer, "check-browser-default.mjs"),
      `import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { Dataset, init } from "./node_modules/nonfic-js/dist/index.js";

const requested = [];
globalThis.fetch = async (url) => {
  requested.push(String(url));
  return new Response(await readFile(url), { headers: { "content-type": "application/wasm" } });
};

await init();
assert.deepEqual(requested, [new URL("./node_modules/nonfic-js/dist/wasm/nonfic_wasm_bg.wasm", import.meta.url).href]);

const dataset = new Dataset({ x: [0, 1, 2], series: [] });
console.log(dataset.rows);
dataset.free();
`,
    );
    const browserOutput = execFileSync(process.execPath, ["check-browser-default.mjs"], {
      cwd: consumer,
      encoding: "utf8",
    });
    assert.equal(browserOutput.trim(), "3");

    const repoRoot = join(packageDir, "..", "..");
    for (const license of ["LICENSE-MIT", "LICENSE-APACHE"]) {
      const installed = readFileSync(join(consumer, "node_modules", "nonfic-js", license));
      const rootCopy = readFileSync(join(repoRoot, license));
      assert.deepEqual(installed, rootCopy, `${license} differs from repo root`);
    }

    const files = run(["pack", "--dry-run", "--json", "--ignore-scripts"], packageDir);
    const names = JSON.parse(files)[0].files.map((file) => file.path);
    for (const expected of [
      "package.json",
      "LICENSE-MIT",
      "LICENSE-APACHE",
      "dist/index.js",
      "dist/node.js",
      "dist/index.d.ts",
      "dist/wasm/nonfic_wasm_bg.wasm",
    ]) {
      assert.ok(names.includes(expected), `${expected} is not in the package`);
    }
    assert.ok(names.every((name) => !name.startsWith("src/") && !name.startsWith("test/")));
  } finally {
    rmSync(scratch, { recursive: true, force: true });
  }
});
