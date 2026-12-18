import { readFileSync } from "node:fs";
import type { InitInput } from "./api.js";
import { state } from "./state.js";
import { initSync } from "./wasm/nonfic_wasm.js";

export * from "./api.js";

initSync({ module: readFileSync(new URL("./wasm/nonfic_wasm_bg.wasm", import.meta.url)) });
state.ready = true;

/**
 * Node loads the module when this package is imported, so the input is ignored,
 * but a promise you pass is still awaited and rejects if it rejects.
 */
export async function init(input?: InitInput | Promise<InitInput>): Promise<void> {
  await input;
}
