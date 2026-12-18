import { fromWasm, NonficError } from "./errors.js";
import { state } from "./state.js";
import { DatasetBuilder, type Dataset as WasmDataset } from "./wasm/nonfic_wasm.js";

/** An array of numbers, or a typed array of numbers. NaN marks a missing value. */
export type NumberArray =
  | readonly number[]
  | Float64Array
  | Float32Array
  | Int32Array
  | Uint32Array
  | Int16Array
  | Uint16Array
  | Int8Array
  | Uint8Array
  | Uint8ClampedArray;

/** How the chart draws a series between two neighboring rows. */
export type Interpolation = "linear" | "stepAfter";

export interface Series {
  /** One value per row. NaN marks a missing value. */
  values: NumberArray;
  interpolation: Interpolation;
}

export interface DatasetInput {
  /** Finite and strictly increasing. */
  x: NumberArray;
  /** Series are referred to by their position in this array. */
  series: readonly Series[];
}

export interface SampleOptions {
  /** Pairs of series positions, `[upper, lower]`: keep every stretch where `upper` is above `lower`. */
  above?: readonly (readonly [number, number])[] | undefined;
  /** Series positions whose changes to keep. Only `stepAfter` series have any. */
  changes?: NumberArray | undefined;
  /** Series positions whose lowest and highest value to keep. */
  extrema?: NumberArray | undefined;
  /** Row indices to keep. */
  rows?: NumberArray | undefined;
  /** Only sample the rows inside `[start, end]`, plus the neighbor outside each edge. */
  range?: readonly [start: number, end: number] | undefined;
  /** An upper limit on the rows returned. Without it, only the rows that must be kept are returned. */
  maxPoints?: number | undefined;
  /** What to do when the rows that must be kept do not fit in `maxPoints`. Defaults to `"error"`. */
  overflow?: "error" | "expand" | undefined;
}

export interface Selection {
  /** Original row indices, sorted and without duplicates. */
  indices: Uint32Array;
  /** One entry per index: a set of `Reason` bits for every reason the row is kept. */
  reasons: Uint16Array;
  /** How many rows must be kept for a reason other than `Reason.Fill`. */
  protected: number;
  /** Whether there are more indices than `maxPoints` allows. */
  budgetExceeded: boolean;
}

const INTERPOLATION_CODES: Record<Interpolation, number> = { linear: 0, stepAfter: 1 };
const OPTION_NAMES = new Set(["above", "changes", "extrema", "rows", "range", "maxPoints", "overflow"]);
const EMPTY = new Float64Array(0);

function isRecord(value: unknown): boolean {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function interpolationCode(interpolation: unknown): number {
  if (typeof interpolation === "string" && Object.hasOwn(INTERPOLATION_CODES, interpolation)) {
    return INTERPOLATION_CODES[interpolation as Interpolation];
  }
  throw new NonficError(`interpolation must be "linear" or "stepAfter"`, {
    kind: "UnknownInterpolation",
    value: String(interpolation),
  });
}

function flattenPairs(pairs: SampleOptions["above"]): Float64Array {
  if (pairs === undefined) {
    return EMPTY;
  }
  if (!Array.isArray(pairs)) {
    throw new NonficError("above must be an array of [upper, lower] pairs", { kind: "BadArgument" });
  }
  const flat = new Float64Array(pairs.length * 2);
  for (let position = 0; position < pairs.length; position++) {
    const entries: unknown = pairs[position];
    if (
      !Array.isArray(entries) ||
      entries.length !== 2 ||
      typeof entries[0] !== "number" ||
      typeof entries[1] !== "number"
    ) {
      throw new NonficError("each entry of above must be [upper, lower], two numbers", {
        kind: "BadArgument",
        position,
      });
    }
    flat[position * 2] = entries[0];
    flat[position * 2 + 1] = entries[1];
  }
  return flat;
}

function expandFrom(options: SampleOptions): boolean {
  for (const option of Object.keys(options)) {
    if (!OPTION_NAMES.has(option)) {
      throw new NonficError(`unknown option "${option}"`, { kind: "UnknownOption", option });
    }
  }
  const overflow = options.overflow ?? "error";
  if (overflow !== "error" && overflow !== "expand") {
    throw new NonficError(`overflow must be "error" or "expand"`, {
      kind: "UnknownOption",
      option: "overflow",
      value: String(overflow),
    });
  }
  return overflow === "expand";
}

/**
 * Synchronized series that share one x axis. The columns are copied into
 * WebAssembly memory once, so call `free()` when you are done with the
 * dataset. At runtime it also has a `[Symbol.dispose]` method, for `using`.
 */
export class Dataset {
  #inner: WasmDataset | undefined;

  constructor(input: DatasetInput) {
    if (!state.ready) {
      throw new NonficError("call `await init()` before creating a Dataset", {
        kind: "NotInitialized",
      });
    }
    if (!isRecord(input)) {
      throw new NonficError("input must be an object", { kind: "BadArgument" });
    }
    if (!Array.isArray(input.series)) {
      throw new NonficError("series must be an array", { kind: "BadArgument" });
    }
    for (let position = 0; position < input.series.length; position++) {
      if (!isRecord(input.series[position])) {
        throw new NonficError("each series must be an object", {
          kind: "BadArgument",
          position,
        });
      }
    }
    let builder: DatasetBuilder | undefined;
    try {
      builder = new DatasetBuilder(input.x);
      for (const series of input.series) {
        builder.addSeries(series.values, interpolationCode(series.interpolation));
      }
      const finished = builder;
      builder = undefined;
      this.#inner = finished.build();
    } catch (thrown) {
      builder?.free();
      throw fromWasm(thrown);
    }
  }

  /** The number of rows. */
  get rows(): number {
    return this.#alive().rows;
  }

  /** The number of series. */
  get seriesCount(): number {
    return this.#alive().seriesCount;
  }

  /** Selects the rows to draw, the same for every series. */
  sample(options: SampleOptions = {}): Selection {
    const inner = this.#alive();
    if (!isRecord(options)) {
      throw new NonficError("options must be an object", { kind: "BadArgument" });
    }
    const expand = expandFrom(options);
    try {
      return inner.sample(
        flattenPairs(options.above),
        options.changes ?? EMPTY,
        options.extrema ?? EMPTY,
        options.rows ?? EMPTY,
        options.range ?? EMPTY,
        options.maxPoints,
        expand,
      ) as Selection;
    } catch (thrown) {
      throw fromWasm(thrown);
    }
  }

  /** Releases the dataset's WebAssembly memory. Safe to call twice. */
  free(): void {
    this.#inner?.free();
    this.#inner = undefined;
  }

  #alive(): WasmDataset {
    if (this.#inner === undefined) {
      throw new NonficError("the dataset was freed", { kind: "Freed" });
    }
    return this.#inner;
  }
}

// Added at runtime and left out of the declarations: a `[Symbol.dispose]` member
// would make every consumer without `lib: esnext.disposable` fail to compile.
if (typeof Symbol.dispose === "symbol") {
  Object.defineProperty(Dataset.prototype, Symbol.dispose, {
    value(this: Dataset) {
      this.free();
    },
    configurable: true,
    writable: true,
  });
}
