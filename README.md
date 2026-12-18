# nonfic

Downsample multi-series charts without inventing false crossings or dropping brief events.

![Standard per-series downsampling (LTTB) inventing false line crossings compared with nonfic keeping both series truthful](https://raw.githubusercontent.com/Yugveer06/nonfic/main/assets/nonfic-banner.gif)

**[Try it in the playground](https://yugveer.me/nonfic/)**

> **Early development.** Nothing is released yet and the API will change.

Most downsamplers thin each line on its own. On a chart with two or more lines—like speed and a speed limit, or two metrics that stay apart—picking different points for each line can make them cross when they never did, or erase a brief spike above a threshold.

**nonfic** picks one shared list of row indices for every line on your chart. You tell it which relationships and events matter, and it keeps them intact within your point budget—or tells you when the budget is too small. You bring your own timestamps, data structures, and chart library.

Available for **Rust** (`crates/nonfic`) and **JavaScript / TypeScript via WebAssembly** ([`packages/nonfic`](packages/nonfic/README.md)).

## Usage

```rust
use nonfic::{Dataset, Interpolation, SampleOptions};

let seconds = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
let mut data = Dataset::new(&seconds).unwrap();
let speed = data.add_series(
    &[60.0, 65.0, 70.0, 90.0, 70.0, 65.0, 60.0],
    Interpolation::Linear,
).unwrap();
let limit = data.add_series(&[80.0; 7], Interpolation::StepAfter).unwrap();

let selection = data
    .sample(&SampleOptions::new().preserve_above(speed, limit))
    .unwrap();
assert_eq!(selection.indices, [0, 2, 3, 4, 6]);
```

Here `nonfic` keeps the start and end (`0`, `6`) plus the stretch where `speed` rises above `limit` (`2`, `3`, `4`), using the same rows for every series. `selection.reasons` explains why each row was kept, `selection.protected` counts the required rows, and `selection.budget_exceeded` reports whether they outgrew `max_points`.

## What it keeps

- **Always:** the first and last row in view, plus the rows around every gap of missing values (the last valid row before, the first missing row, and the first valid row after).
- **`preserve_above(upper, lower)`:** every stretch where `upper` goes above `lower`, keeping where it starts, peaks, and ends. Checked one way; swap the arguments to check both directions.
- **`preserve_changes(series)`:** both rows around every step change in a `StepAfter` series.
- **`preserve_extrema(series)`:** the lowest and highest point of a series.
- **`preserve_rows(rows)`:** specific row indices you want to keep whenever they fall inside the active range.
- **`x_range(start, end)`:** zoom into `[start, end]`, keeping the rows inside plus the immediate neighbor outside each edge so lines enter and exit cleanly.

**Point budget:** Set `max_points` to cap how many rows come back (omit it to return only the required rows). A row needed by multiple rules is counted once and keeps every reason in `selection.reasons`. If the required rows exceed `max_points`, `Overflow::Error` (default) returns an error with the minimum count needed, while `Overflow::Expand` keeps them all and sets `selection.budget_exceeded`. When spare budget remains, it fills in the min and max of each series across equal-width x buckets, cycling through series in the order you added them and skipping buckets where a series is flat. Points still left over go one by one wherever the drawn lines are furthest from your data, relative to each series' range.

## What your data and chart must do

- **x values:** finite and strictly increasing. Duplicate x values are rejected—merge or nudge them first.
- **Series values:** `f64`, with `NaN` for missing values (infinity is rejected). Convert sentinel values like `0` or `-1` to `NaN` yourself.
- **Line style:** declare each series as `Linear` or `StepAfter`, and render it the same way.
- **Renderer:** the guarantees hold when your chart breaks lines across missing values, plots only the selected rows, shares one linear y axis for compared series, and disables any extra built-in decimation.

## Versioning

The Rust crate and the npm package always share one version. nonfic follows [Semantic Versioning](https://semver.org), and which indices it selects is part of the contract:

- **Breaking changes** need a new major version, or a new minor version before 1.0. They include incompatible API changes and changes to guaranteed output, such as which events are protected, documented tie rules, ordering or overflow behavior.
- **Minor releases** may also choose different fill points for the same input and options, or raise the minimum supported Rust version.
- **Patch releases** never change the selected indices, except to fix a violation of a documented guarantee. Before 1.0 they may add new API.
- Within one version, the same input and options give the same indices on every platform, native and Wasm.
- A broken release is yanked from crates.io and deprecated on npm once a fix is out.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
