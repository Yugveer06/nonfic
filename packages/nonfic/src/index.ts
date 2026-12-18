import type { InitInput } from "./api.js";
import { state } from "./state.js";
import initWasm from "./wasm/nonfic_wasm.js";

export * from "./api.js";

/**
 * Loads the WebAssembly module. Call and await it once before creating a
 * `Dataset`. Without an argument the module is fetched from next to this file;
 * pass a URL, bytes or a compiled module if your host serves it elsewhere.
 * Calling it again returns immediately.
 */
export async function init(input?: InitInput | Promise<InitInput>): Promise<void> {
  await initWasm(input === undefined ? undefined : { module_or_path: input as never });
  state.ready = true;
}
