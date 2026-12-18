export { Dataset } from "./dataset.js";
export type {
  DatasetInput,
  Interpolation,
  NumberArray,
  SampleOptions,
  Selection,
  Series,
} from "./dataset.js";
export { NonficError, isNonficError } from "./errors.js";
export type { NonficErrorDetails, NonficErrorKind } from "./errors.js";
export { Reason, hasReason, reasonNames } from "./reasons.js";
export type { ReasonName } from "./reasons.js";

/**
 * Where to load the WebAssembly module from: a URL or path, a `fetch`
 * `Response`, the bytes, or an already compiled `WebAssembly.Module`, or a
 * promise of any of them.
 */
export type InitInput = string | object;
