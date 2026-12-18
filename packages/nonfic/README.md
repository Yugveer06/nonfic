# nonfic-js

Downsample synchronized time series for charts while preserving the relationships you specify.

![Standard per-series downsampling (LTTB) inventing false line crossings compared with nonfic keeping both series truthful](https://raw.githubusercontent.com/Yugveer06/nonfic/main/assets/nonfic-banner.gif)

**[Try the interactive playground](https://yugveer.me/nonfic/)** | **[GitHub](https://github.com/Yugveer06/nonfic)** | **[crates.io](https://crates.io/crates/nonfic)**

Reducing each chart series on its own can make two lines cross that never did, or drop a brief event. nonfic picks one shared set of original row indices for all series, keeps the events you mark important, and tells you when the point budget is too small. You keep your own timestamps, payloads, and renderer. It is a WebAssembly build of the [nonfic Rust crate](https://github.com/Yugveer06/nonfic).

## Installation

```sh
npm install nonfic-js
```

## Usage

```js
import { Dataset, init } from "nonfic-js";

await init(); // in a browser; Node loads the module for you

const data = new Dataset({
  x: [0, 1, 2, 3, 4, 5, 6],
  series: [
    { values: [60, 65, 70, 90, 70, 65, 60], interpolation: "linear" },
    { values: [80, 80, 80, 80, 80, 80, 80], interpolation: "stepAfter" },
  ],
});

const { indices, reasons } = data.sample({ above: [[0, 1]] });
// indices: Uint32Array [0, 2, 3, 4, 6]

data.free();
```

The dataset copies its columns into WebAssembly memory once, so repeated `sample` calls while panning and zooming only pay for sampling. Call `free()` when you are done with it.

## Options

Series are referred to by their position in `series`.

| Option      | Keeps                                                                                                  |
| ----------- | ------------------------------------------------------------------------------------------------------ |
| `above`     | `[upper, lower]` pairs: every stretch where `upper` is above `lower`, with its x range and largest gap |
| `changes`   | both rows around every change in a `stepAfter` series                                                  |
| `extrema`   | the lowest and highest value of a series                                                               |
| `rows`      | row indices you name                                                                                   |
| `range`     | `[start, end]`: only sample the rows inside, plus the neighbor outside each edge                       |
| `maxPoints` | an upper limit on the rows returned; without it only the rows that must be kept                        |
| `overflow`  | `"error"` (default) or `"expand"` when the rows that must be kept exceed `maxPoints`                   |

The first and last row of the range and the rows around every run of missing values are always kept. `reasons` has one entry per index, a set of `Reason` bits for every reason that row is kept; use `reasonNames(mask)` or `hasReason(mask, Reason.Peak)`.

## What your data and chart must do

- `x` is finite and strictly increasing. Repeated values are rejected on purpose: merge or nudge them first.
- Values are numbers. `NaN` marks a missing value; infinity is rejected. Convert sentinels such as `0` or `-1` to `NaN` yourself.
- Draw each series the way you declared it, `"linear"` or `"stepAfter"`.
- The guarantees hold only if the chart breaks lines at missing values, draws only the selected rows, puts compared series on one linear y axis and applies no further decimation.

## Errors

Every rejected input throws a `NonficError`. Narrow on `error.details.kind`:

```js
import { isNonficError } from "nonfic-js";

try {
  data.sample({ above: [[0, 1]], maxPoints: 3 });
} catch (error) {
  if (isNonficError(error) && error.details.kind === "BudgetTooSmall") {
    console.log(`need ${error.details.required} points`);
  }
}
```

## Loading the WebAssembly module

In Node the module loads when the package is imported. Elsewhere, `await init()` fetches it from next to the package, which Vite and other bundlers that understand `new URL(..., import.meta.url)` handle for you. If you serve it yourself, pass a URL, bytes, a `fetch` `Response` or a compiled `WebAssembly.Module` to `init`. The module loads once and later inputs are ignored, but each call still waits for a promise you pass and rejects if it rejects.

With Vite 7 (seen in 7.3.8; Vite 8.4.4 works with defaults), dev pre-bundling moves the package so the default `init()` receives HTML instead of the Wasm file. Exclude the package in `vite.config`:

```js
optimizeDeps: {
  exclude: ["nonfic-js"],
}
```

In TypeScript, call `free()` because `using` does not type-check: `[Symbol.dispose]` is left out of the declarations so projects without `lib: esnext.disposable` still compile. Plain JavaScript can still use `using`.
