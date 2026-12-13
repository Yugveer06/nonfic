//! Downsample synchronized time series for charts while preserving the
//! relationships you specify.
//!
//! nonfic returns one sorted set of original row indices shared by every
//! series, so timestamps, tooltips and payloads keep pointing at the same
//! source row. There is no public API yet.

#![forbid(unsafe_code)]
#![warn(missing_docs)]
