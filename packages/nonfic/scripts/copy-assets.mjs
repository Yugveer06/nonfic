import { cpSync, rmSync } from "node:fs";

rmSync("dist/wasm", { recursive: true, force: true });
cpSync("src/wasm", "dist/wasm", { recursive: true });
for (const license of ["LICENSE-MIT", "LICENSE-APACHE"]) {
  cpSync(`../../${license}`, license);
}
