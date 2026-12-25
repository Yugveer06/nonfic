# nonfic

Downsample multi-series charts without inventing false crossings or dropping brief events.

![Standard per-series downsampling (LTTB) inventing false line crossings compared with nonfic keeping both series truthful](https://raw.githubusercontent.com/Yugveer06/nonfic/main/assets/nonfic-banner.gif)

**[Try the interactive playground](https://yugveer.me/nonfic/)** | **[crates.io](https://crates.io/crates/nonfic)** | **[npm](https://www.npmjs.com/package/nonfic-js)** | **[docs.rs](https://docs.rs/nonfic)**

Most downsamplers reduce each line on its own. On a chart with two or more lines (such as speed and a speed limit), picking different points for each line can make them cross when they never did or erase a brief spike above a threshold.

**nonfic** selects one shared list of row indices for every line on your chart. You specify which relationships and events matter, and it keeps them intact within your point budget or tells you when the budget is too small. You keep your own timestamps, data structures, and chart library.

## Installation

### Rust

```sh
cargo add nonfic
```

### JavaScript / TypeScript (WebAssembly)

```sh
npm install nonfic-js
```

## Usage

### Rust

```rust
use nonfic::{Dataset, Interpolation, SampleOptions};

let seconds = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
let mut data = Dataset::new(&seconds).unwrap();
let speed = data
    .add_series(&[60.0, 65.0, 70.0, 90.0, 70.0, 65.0, 60.0], Interpolation::Linear)
    .unwrap();
let limit = data
    .add_series(&[80.0; 7], Interpolation::StepAfter)
    .unwrap();

let selection = data
    .sample(&SampleOptions::new().preserve_above(speed, limit))
    .unwrap();
assert_eq!(selection.indices, [0, 2, 3, 4, 6]);
```

### JavaScript / TypeScript

```js
import { Dataset, init } from "nonfic-js";

await init(); // Required in browsers; Node loads the Wasm module automatically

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

In both examples, `nonfic` keeps the start and end (`0`, `6`) plus the stretch where `speed` rises above `limit` (`2`, `3`, `4`), using the same rows for every series. `reasons` explains why each row was kept, `protected` counts the required rows, and `budget_exceeded` (`budgetExceeded` in JS) reports whether they outgrew the budget.

See [`packages/nonfic/README.md`](packages/nonfic/README.md) for full JS/TS options, error handling, and bundler notes.

## What it keeps

- **Always:** the first and last row in view, plus the rows around every gap of missing values (the last valid row before, the first missing row, and the first valid row after).
- **`preserve_above(upper, lower)`:** every stretch where `upper` goes above `lower`, keeping its start, peak, and end. Checked one way; swap the arguments to check both directions.
- **`preserve_changes(series)`:** both rows around every step change in a `StepAfter` series.
- **`preserve_extrema(series)`:** the lowest and highest value of a series.
- **`preserve_rows(rows)`:** specific row indices to keep whenever they fall inside the active range.
- **`x_range(start, end)`:** zoom into `[start, end]`, keeping the rows inside plus the immediate neighbor outside each edge so lines enter and exit cleanly.

**Point budget:** Set `max_points` (`maxPoints` in JS) to cap the returned rows, or omit it to return only the required rows. Shared rows count once and retain all reasons. If required rows exceed the budget, `Overflow::Error` (default) returns the minimum count needed, while `Overflow::Expand` keeps all of them and flags `budget_exceeded`. Spare budget fills the min and max of each series across equal-width x buckets (skipping flat buckets), then spends leftover points where the lines are drawn worst, favoring wide errors over narrow ones.

## Requirements for your data and chart

- **x values:** finite and strictly increasing. Duplicate x values are rejected, so merge or nudge them first.
- **Series values:** `f64` numbers, using `NaN` for missing values (infinity is rejected). Convert sentinels like `0` or `-1` to `NaN` yourself.
- **Interpolation:** declare each series as `Linear` or `StepAfter` and draw it the same way.
- **Renderer:** guarantees hold when your chart breaks lines at missing values, plots only the selected rows, shares one linear y axis for compared series, and disables any extra built-in decimation.

## License

Dual-licensed under [Apache-2.0](LICENSE-APACHE) or [MIT](LICENSE-MIT), at your option. See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines and versioning policy.
