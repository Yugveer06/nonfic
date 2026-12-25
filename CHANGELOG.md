# Changelog

## 0.2.0 - 2026-12-25

- Output: Improved low-budget charts by spending leftover points on wide errors as well as tall peaks, so smaller curves are less often drawn flat. ([#26](https://github.com/Yugveer06/nonfic/pull/26))

## 0.1.1 - 2026-12-18

- Breaking: Changed step-change preservation to require `preserve_changes` or participation in `preserve_above`. ([#4](https://github.com/Yugveer06/nonfic/pull/4))
- Breaking: Changed `Dataset::new` to borrow the x values for the lifetime of the dataset. ([#5](https://github.com/Yugveer06/nonfic/pull/5))
- Breaking: Renamed `Error::NonFiniteValue` to `Error::InfiniteValue`. ([#6](https://github.com/Yugveer06/nonfic/pull/6))
- Output: Changed `max_points` to fill spare budget with each series' minimum and maximum rows. ([#5](https://github.com/Yugveer06/nonfic/pull/5))
- Output: Improved spare budget fill to skip flat buckets and spend leftover points where drawn lines are furthest from the data. ([#20](https://github.com/Yugveer06/nonfic/pull/20))
- Added `Dataset` for selecting one shared set of rows across synchronized series. ([#3](https://github.com/Yugveer06/nonfic/pull/3))
- Added `SampleOptions::preserve_above` to keep every stretch where one series is above another, along with its largest gap. ([#3](https://github.com/Yugveer06/nonfic/pull/3))
- Added point budgets with error and expand overflow modes. ([#4](https://github.com/Yugveer06/nonfic/pull/4))
- Added explicit row preservation with `preserve_rows`. ([#4](https://github.com/Yugveer06/nonfic/pull/4))
- Added missing values: NaN marks a missing row. Lines break there, and the rows around each gap are always kept. ([#6](https://github.com/Yugveer06/nonfic/pull/6))
- Added `SampleOptions::x_range` and `Error::InvalidRange` to support viewport-scoped sampling while preserving crossing edge segments. ([#7](https://github.com/Yugveer06/nonfic/pull/7))
- Added `SampleOptions::preserve_extrema` to keep the lowest and highest value of a series. ([#8](https://github.com/Yugveer06/nonfic/pull/8))
- Added `Selection::reasons` and `Selection::protected` to report why each row was kept and how many rows the budget must fit. ([#9](https://github.com/Yugveer06/nonfic/pull/9))
- Improved `Selection::reasons` for an `x_range`: a step change or a run of missing values at the edge now also marks the outside neighbor row it touches. ([#11](https://github.com/Yugveer06/nonfic/pull/11))
- Added the `nonfic-js` npm package for JavaScript and TypeScript. ([#15](https://github.com/Yugveer06/nonfic/pull/15))

## 0.1.0 - 2026-12-18

- Initial crates.io release; the npm package (`nonfic-js`) ships starting in `0.1.1`.
