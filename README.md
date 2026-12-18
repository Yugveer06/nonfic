# nonfic

Downsample synchronized time series for charts while preserving the relationships you specify.

> **Early development.** Nothing is released yet and the API will change.

Reducing each chart series on its own can make two lines cross that never did, or drop a brief event such as a threshold violation. For example, given `a = [0, 6, 1, 9, 9]` and `b = [3, 8, 3, 11, 11]` at `x = [0, 1, 2, 3, 4]`, `a` stays below `b` at every row, yet keeping rows `[0, 1, 4]` for `a` and `[0, 2, 4]` for `b` draws `a = 6` above `b = 3` at `x = 1`.

nonfic picks one sorted, duplicate-free set of original row indices shared by all series, keeps the events you mark important, and tells you when the point budget is too small. You keep your own timestamps, payloads and renderer.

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

Here nonfic keeps the endpoints (`0`, `6`) and the stretch where `speed` rises above `limit` (`2`, `3`, `4`), using the same row indices for every series. `selection.reasons` records why each row was kept, `selection.protected` counts rows kept for a reason other than spare budget, and `selection.budget_exceeded` reports whether they outgrew `max_points`.

## What it keeps

- **Always:** the first and last row of the active range, plus the rows around every run of missing values (last row before, first missing row, first row after).
- **`preserve_above(upper, lower)`:** every stretch where `upper` is strictly above `lower`, keeping its x range and largest gap. Looks one way only; swap the arguments for the other direction.
- **`preserve_changes(series)`:** both rows around every change in a `StepAfter` series.
- **`preserve_extrema(series)`:** the lowest and highest value of a series.
- **`preserve_rows(rows)`:** original row indices you name when they lie in the active range.
- **`x_range(start, end)`:** rows inside `[start, end]`, plus the outside neighbor of any segment crossing an edge.

**Point budget:** `max_points` sets an upper limit (omit it to keep only protected rows). Each protected row counts once, even when several rules need it, and keeps all of its reasons in `selection.reasons`. If protected rows exceed `max_points`, `Overflow::Error` (the default) fails with the required count, while `Overflow::Expand` keeps them all and sets `selection.budget_exceeded`. A range that fits `max_points` is kept whole. Otherwise spare budget goes to the minimum and maximum of each series in equal-width x buckets, and when it can't cover every series, series take slots in the order you added them.

## What your data and chart must do

- **x values:** finite and strictly increasing. Repeated x values are rejected on purpose because a chart cannot draw two values at one x; merge repeated rows or nudge their x first.
- **Series values:** `f64`, where `NaN` marks a missing value and infinity is rejected. Convert sentinel values such as `0` or `-1` to `NaN` yourself.
- **Interpolation:** declare each series as `Linear` or `StepAfter`, and draw it that way.
- **Renderer:** the guarantees hold only if the chart breaks lines at missing values instead of connecting across them, draws only the selected rows, puts compared series on one linear y axis, and applies no further decimation.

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
