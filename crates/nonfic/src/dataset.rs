use crate::events::{
    Series, change_indices, crossing_indices, extreme_indices, gap_indices, peak_indices,
};
use crate::fill::fill_indices;
use crate::reasons::{Marks, Reason, Reasons, annotate, merge};
use crate::{Error, Interpolation};

/// Synchronized series that share one x axis.
#[derive(Clone, Debug)]
pub struct Dataset<'a> {
    x: &'a [f64],
    series: Vec<Series<'a>>,
}

/// Identifies a series. Only valid for the [`Dataset`] that returned it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SeriesId(usize);

#[derive(Clone, Copy)]
pub(crate) struct Window {
    pub(crate) lo: usize,
    pub(crate) hi: usize,
    pub(crate) first_in: usize,
    pub(crate) after_in: usize,
}

/// What [`Dataset::sample`] must preserve.
#[non_exhaustive]
#[derive(Clone, Debug, Default)]
pub struct SampleOptions {
    above: Vec<(SeriesId, SeriesId)>,
    changes: Vec<SeriesId>,
    extrema: Vec<SeriesId>,
    rows: Vec<usize>,
    x_range: Option<(f64, f64)>,
    max_points: Option<usize>,
    overflow: Overflow,
}

/// What to do when the protected rows do not fit in the point budget.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Overflow {
    /// Fail with [`Error::BudgetTooSmall`].
    #[default]
    Error,
    /// Keep every protected row and set [`Selection::budget_exceeded`].
    Expand,
}

/// The rows chosen by [`Dataset::sample`].
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    /// Original row indices, sorted and without duplicates.
    pub indices: Vec<usize>,
    /// Every reason each row is kept, one entry per index.
    pub reasons: Vec<Reasons>,
    /// How many rows must be kept for a reason other than [`Reason::Fill`].
    ///
    /// This is the smallest [`SampleOptions::max_points`] that fits them, and
    /// what [`Error::BudgetTooSmall`] reports as `required`.
    pub protected: usize,
    /// Whether there are more indices than the point budget allows.
    pub budget_exceeded: bool,
}

impl<'a> Dataset<'a> {
    /// Creates a dataset from x values that are finite and strictly increasing.
    ///
    /// Repeated x values are rejected on purpose: a chart cannot draw two
    /// values at one x, so crossings and ranges there would be ambiguous.
    /// Merge repeated rows or nudge their x before calling this.
    pub fn new(x: &'a [f64]) -> Result<Self, Error> {
        if x.is_empty() {
            return Err(Error::EmptyInput);
        }
        if let Some(row) = x.iter().position(|value| !value.is_finite()) {
            return Err(Error::NonFiniteX { row });
        }
        if let Some(previous) = x.windows(2).position(|pair| pair[0] >= pair[1]) {
            return Err(Error::NonIncreasingX { row: previous + 1 });
        }

        Ok(Self {
            x,
            series: Vec::new(),
        })
    }

    /// Adds a series with one value per row.
    ///
    /// NaN marks a missing value. Lines are broken at missing values, so the
    /// guarantees only hold for a chart that breaks lines there instead of
    /// connecting across them. A segment with a missing end is not drawn and
    /// never counts as a crossing. Infinite values are rejected.
    pub fn add_series(
        &mut self,
        values: &'a [f64],
        interpolation: Interpolation,
    ) -> Result<SeriesId, Error> {
        let rows = self.x.len();
        if values.len() != rows {
            return Err(Error::LengthMismatch {
                expected: rows,
                actual: values.len(),
            });
        }
        if let Some(row) = values.iter().position(|value| value.is_infinite()) {
            return Err(Error::InfiniteValue { row });
        }

        let id = SeriesId(self.series.len());
        self.series.push(Series {
            values,
            interpolation,
        });
        Ok(id)
    }

    /// Selects one set of rows to draw for every series.
    ///
    /// Only rows in the active range are selected. That is the whole dataset,
    /// or with [`SampleOptions::x_range`] the rows inside `[start, end]` plus
    /// the neighbor outside each edge that a segment crosses.
    ///
    /// The first and last row of the active range are always kept. For every
    /// run of missing values in any series, so are the last row before it, its
    /// first row and the first row after it. Both rows around every change in
    /// a [`StepAfter`](Interpolation::StepAfter) series are kept when the
    /// series is passed to [`SampleOptions::preserve_changes`] or used by
    /// [`SampleOptions::preserve_above`]. Rows passed to
    /// [`SampleOptions::preserve_rows`] are kept when they are in the active
    /// range. So are the lowest and highest value of every series passed to
    /// [`SampleOptions::preserve_extrema`]. [`SampleOptions::max_points`] describes how spare budget is used.
    ///
    /// A row kept for several reasons appears once and counts once toward the
    /// budget, with every reason in [`Selection::reasons`]. When the whole
    /// active range fits the budget, the rows nothing protects are
    /// [`Reason::Fill`].
    pub fn sample(&self, options: &SampleOptions) -> Result<Selection, Error> {
        self.validate_options(options)?;
        let Some(window) = self.window(options.x_range) else {
            return Ok(Selection {
                indices: Vec::new(),
                reasons: Vec::new(),
                protected: 0,
                budget_exceeded: false,
            });
        };

        let protected = self.protected_rows(options, window);
        let required = protected.len();
        let max_points = options.max_points.unwrap_or(required);
        let budget_exceeded = required > max_points;
        if budget_exceeded && options.overflow == Overflow::Error {
            return Err(Error::BudgetTooSmall {
                required,
                max_points,
            });
        }

        let active_rows = window.hi - window.lo + 1;
        let (indices, reasons) = if active_rows <= max_points {
            annotate(window.lo..=window.hi, &protected)
        } else if required >= max_points || self.series.is_empty() {
            protected.into_iter().unzip()
        } else {
            let rows: Vec<usize> = protected.iter().map(|&(row, _)| row).collect();
            let filled = fill_indices(self.x, &self.series, window, &rows, max_points);
            annotate(filled.into_iter(), &protected)
        };
        Ok(Selection {
            indices,
            reasons,
            protected: required,
            budget_exceeded,
        })
    }

    fn validate_options(&self, options: &SampleOptions) -> Result<(), Error> {
        if let Some((start, end)) = options.x_range {
            if !start.is_finite() || !end.is_finite() || start > end {
                return Err(Error::InvalidRange);
            }
        }
        for &series in options.changes.iter().chain(&options.extrema) {
            self.series(series)?;
        }
        let rows = self.x.len();
        for &row in &options.rows {
            if row >= rows {
                return Err(Error::RowOutOfRange { row });
            }
        }
        for &(upper, lower) in &options.above {
            self.series(upper)?;
            self.series(lower)?;
        }
        Ok(())
    }

    fn window(&self, x_range: Option<(f64, f64)>) -> Option<Window> {
        let rows = self.x.len();
        let Some((start, end)) = x_range else {
            return Some(Window {
                lo: 0,
                hi: rows - 1,
                first_in: 0,
                after_in: rows,
            });
        };
        if end < self.x[0] || start > self.x[rows - 1] {
            return None;
        }

        let first_in = self.x.partition_point(|&value| value < start);
        let lo = if first_in > 0 && self.x[first_in] > start {
            first_in - 1
        } else {
            first_in
        };

        let after_in = self.x.partition_point(|&value| value <= end);
        let hi = if after_in < rows && self.x[after_in - 1] < end {
            after_in
        } else {
            after_in - 1
        };

        Some(Window {
            lo,
            hi,
            first_in,
            after_in,
        })
    }

    fn protected_rows(&self, options: &SampleOptions, window: Window) -> Vec<(usize, Reasons)> {
        let inside = window.first_in..window.after_in;
        let mut marks = Marks::new(window);
        if !inside.is_empty() {
            marks.mark(window.first_in, Reason::Edge);
            marks.mark(window.after_in - 1, Reason::Edge);
        }
        if window.lo < window.first_in {
            marks.mark(window.lo, Reason::Boundary);
        }
        if window.hi >= window.after_in {
            marks.mark(window.hi, Reason::Boundary);
        }

        for series in &self.series {
            for row in gap_indices(&series.values[window.lo..=window.hi]) {
                marks.mark(row + window.lo, Reason::Gap);
            }
        }
        for &id in &options.changes {
            self.protect_changes(&mut marks, window, &self.series[id.0]);
        }
        for &(upper, lower) in &options.above {
            self.protect_changes(&mut marks, window, &self.series[upper.0]);
            self.protect_changes(&mut marks, window, &self.series[lower.0]);
            let upper = self.series[upper.0].slice(inside.clone());
            let lower = self.series[lower.0].slice(inside.clone());
            marks.mark_inside(crossing_indices(&upper, &lower), Reason::Crossing);
            marks.mark_inside(peak_indices(&upper, &lower), Reason::Peak);
        }
        for &row in &options.rows {
            if (window.lo..=window.hi).contains(&row) {
                marks.mark(row, Reason::Requested);
            }
        }

        let mut protected = marks.entries;
        merge(&mut protected);

        let mut extrema = Marks::new(window);
        for &id in &options.extrema {
            let values = &self.series[id.0].values[inside.clone()];
            let kept = |row: usize| {
                let row = row + window.first_in;
                protected
                    .binary_search_by_key(&row, |&(kept, _)| kept)
                    .is_ok()
            };
            extrema.mark_inside(extreme_indices(values, kept), Reason::Extremum);
        }
        protected.extend(extrema.entries);
        merge(&mut protected);

        protected
    }

    fn protect_changes(&self, marks: &mut Marks, window: Window, series: &Series<'a>) {
        if series.interpolation != Interpolation::StepAfter {
            return;
        }
        // The jump into the first row inside the range is drawn even when the
        // row before it lies outside, so that pair counts. The jump past the
        // right edge is not drawn.
        for row in change_indices(&series.values[window.lo..window.after_in]) {
            marks.mark(row + window.lo, Reason::Change);
        }
    }

    fn series(&self, id: SeriesId) -> Result<&Series<'a>, Error> {
        self.series.get(id.0).ok_or(Error::UnknownSeries)
    }
}

impl SampleOptions {
    /// Creates options with no relationships to preserve.
    pub fn new() -> Self {
        Self::default()
    }

    /// Preserves every stretch where `upper` is strictly above `lower`.
    ///
    /// Each stretch keeps its x range and largest gap when both series share a
    /// linear y axis and are drawn with their declared [`Interpolation`]. Ties
    /// for the largest gap keep the earliest row. Gaps are `upper - lower`, so
    /// values far enough apart to overflow `f64` tie.
    ///
    /// This only looks one way. To keep stretches where a series is below
    /// another, swap the arguments. Call it twice for both directions.
    pub fn preserve_above(mut self, upper: SeriesId, lower: SeriesId) -> Self {
        self.above.push((upper, lower));
        self
    }

    /// Preserves both rows around every change in a
    /// [`StepAfter`](Interpolation::StepAfter) series.
    ///
    /// Linear series are continuous, so this adds nothing for them.
    pub fn preserve_changes(mut self, series: SeriesId) -> Self {
        self.changes.push(series);
        self
    }

    /// Preserves the lowest and highest value of `series` among the rows in the
    /// active range.
    ///
    /// Missing values are ignored. A row that is already kept and holds an
    /// extreme value counts for it, so nothing is added. Otherwise the
    /// earliest row with that value is kept. Rows outside the x range, such as
    /// the neighbors kept for crossing segments, are not considered.
    pub fn preserve_extrema(mut self, series: SeriesId) -> Self {
        self.extrema.push(series);
        self
    }

    /// Always keeps the given original row indices when they lie in the
    /// active range.
    pub fn preserve_rows(mut self, rows: &[usize]) -> Self {
        self.rows.extend_from_slice(rows);
        self
    }

    /// Restricts sampling to the x interval `[start, end]`.
    ///
    /// When a segment crosses `start` or `end`, both of its endpoints are kept
    /// so the rendered lines and steps across the edge stay exact. Those
    /// boundary rows are in the active range, so they appear in
    /// [`Selection::indices`] and count toward [`SampleOptions::max_points`],
    /// while spare fill stays inside `[start, end]`.
    ///
    /// Returns an empty [`Selection`] if `[start, end]` does not overlap the
    /// dataset's x range. Fails with [`Error::InvalidRange`] if `start` or
    /// `end` is not finite, or if `start > end`.
    pub fn x_range(mut self, start: f64, end: f64) -> Self {
        self.x_range = Some((start, end));
        self
    }

    /// Sets the point budget, an upper limit that may not be used in full.
    ///
    /// An active range that fits is kept whole. Otherwise, the budget left
    /// after the protected rows goes to the minimum and maximum of every series
    /// in equal-width x buckets. When there isn't room for one bucket, series
    /// take their minimum, then maximum, in the order they were added.
    ///
    /// Buckets where a series is flat take no rows for it. Rows left over go one
    /// at a time to where the lines are drawn worst, until every line is exact.
    /// That weighs the distance from the drawn line, relative to its series'
    /// range, against the x distance to the nearest kept row, so a wide shallow
    /// error can outrank a narrow tall one. Rows can also stay unspent when
    /// finding them would take too long.
    ///
    /// Ties keep a protected row if there is one, otherwise the earliest row.
    pub fn max_points(mut self, max_points: usize) -> Self {
        self.max_points = Some(max_points);
        self
    }

    /// Sets what happens when the protected rows do not fit in the budget.
    pub fn overflow(mut self, overflow: Overflow) -> Self {
        self.overflow = overflow;
        self
    }
}
