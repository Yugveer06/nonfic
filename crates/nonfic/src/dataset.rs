use crate::events::{Series, change_indices, crossing_indices, gap_indices, peak_indices};
use crate::fill::fill_indices;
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

/// What [`Dataset::sample`] must preserve.
#[non_exhaustive]
#[derive(Clone, Debug, Default)]
pub struct SampleOptions {
    above: Vec<(SeriesId, SeriesId)>,
    changes: Vec<SeriesId>,
    rows: Vec<usize>,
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
    /// Whether there are more indices than the point budget allows.
    pub budget_exceeded: bool,
}

impl<'a> Dataset<'a> {
    /// Creates a dataset from x values that are finite and strictly increasing.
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
    /// The first and last row are always kept. For every run of missing values
    /// in any series, so are the last row before it, its first row and the
    /// first row after it. Both rows around every change
    /// in a [`StepAfter`](Interpolation::StepAfter) series are kept when the
    /// series is passed to [`SampleOptions::preserve_changes`] or used by
    /// [`SampleOptions::preserve_above`]. Rows passed to
    /// [`SampleOptions::preserve_rows`] are always kept.
    /// [`SampleOptions::max_points`] describes how spare budget is used.
    pub fn sample(&self, options: &SampleOptions) -> Result<Selection, Error> {
        let protected = self.protected_indices(options)?;
        let max_points = options.max_points.unwrap_or(protected.len());
        let budget_exceeded = protected.len() > max_points;
        if budget_exceeded && options.overflow == Overflow::Error {
            return Err(Error::BudgetTooSmall {
                required: protected.len(),
                max_points,
            });
        }

        let rows = self.x.len();
        let indices = if rows <= max_points {
            (0..rows).collect()
        } else if protected.len() >= max_points || self.series.is_empty() {
            protected
        } else {
            fill_indices(self.x, &self.series, &protected, max_points)
        };
        Ok(Selection {
            indices,
            budget_exceeded,
        })
    }

    fn protected_indices(&self, options: &SampleOptions) -> Result<Vec<usize>, Error> {
        let rows = self.x.len();
        let mut indices = vec![0, rows - 1];
        for series in &self.series {
            indices.extend(gap_indices(series.values));
        }
        for &series in &options.changes {
            self.protect_changes(&mut indices, self.series(series)?);
        }
        for &row in &options.rows {
            if row >= rows {
                return Err(Error::RowOutOfRange { row });
            }
            indices.push(row);
        }
        for &(upper, lower) in &options.above {
            let (upper, lower) = (self.series(upper)?, self.series(lower)?);
            self.protect_changes(&mut indices, upper);
            self.protect_changes(&mut indices, lower);
            indices.extend(crossing_indices(upper, lower));
            indices.extend(peak_indices(upper, lower));
        }
        indices.sort_unstable();
        indices.dedup();

        Ok(indices)
    }

    fn protect_changes(&self, indices: &mut Vec<usize>, series: &Series<'a>) {
        if series.interpolation == Interpolation::StepAfter {
            indices.extend(change_indices(series.values));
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
    /// for the largest gap keep the earliest row.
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

    /// Always keeps the given original row indices.
    pub fn preserve_rows(mut self, rows: &[usize]) -> Self {
        self.rows.extend_from_slice(rows);
        self
    }

    /// Sets the point budget, an upper limit that may not be used in full.
    ///
    /// A dataset that fits is kept whole. Otherwise, the budget left after the
    /// protected rows goes to the minimum and maximum of every series in
    /// equal-width x buckets. When there isn't room for one bucket, series take
    /// their minimum, then maximum, in the order they were added.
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
