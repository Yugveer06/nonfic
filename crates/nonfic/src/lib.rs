//! Downsample synchronized time series for charts while preserving the
//! relationships you specify.
//!
//! nonfic returns one sorted set of original row indices shared by every
//! series, so timestamps, tooltips and payloads keep pointing at the same
//! source row.
//!
//! ```
//! use nonfic::{Dataset, Interpolation, SampleOptions};
//!
//! let seconds = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
//! let mut data = Dataset::new(&seconds)?;
//! let speed = data.add_series(
//!     &[60.0, 65.0, 70.0, 90.0, 70.0, 65.0, 60.0],
//!     Interpolation::Linear,
//! )?;
//! let limit = data.add_series(&[80.0; 7], Interpolation::StepAfter)?;
//!
//! let selection = data.sample(&SampleOptions::new().preserve_above(speed, limit))?;
//! assert_eq!(selection.indices, [0, 2, 3, 4, 6]);
//! # Ok::<(), nonfic::Error>(())
//! ```
//!
//! # Input and renderer contract
//!
//! - x is finite and strictly increasing. Repeated values are rejected.
//! - Values are `f64`. NaN marks a missing value and infinity is rejected.
//!   Convert sentinels such as `0` or `-1` to NaN before adding a series.
//! - Each series declares how the chart draws it, [`Interpolation::Linear`] or
//!   [`Interpolation::StepAfter`].
//!
//! The guarantees hold only when the renderer draws exactly that: it breaks
//! lines at missing values, uses the declared interpolation, puts compared
//! series on one linear y axis, draws only the selected rows and applies no
//! further decimation.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod dataset;
mod error;
mod events;
mod fill;
mod reasons;

pub use dataset::{Dataset, Overflow, SampleOptions, Selection, SeriesId};
pub use error::Error;
pub use reasons::{Reason, Reasons};

/// How the chart draws a series between two neighboring rows.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Interpolation {
    /// A straight line from each row to the next.
    Linear,
    /// Each value holds until the next row, then jumps.
    StepAfter,
}
