use crate::events::{Series, change_indices, crossing_indices, peak_indices};
use crate::{Error, Interpolation};

/// Synchronized series that share one x axis.
#[derive(Clone, Debug)]
pub struct Dataset<'a> {
    rows: usize,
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
}

/// The rows chosen by [`Dataset::sample`].
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    /// Original row indices, sorted and without duplicates.
    pub indices: Vec<usize>,
}

impl<'a> Dataset<'a> {
    /// Creates a dataset from x values that are finite and strictly increasing.
    pub fn new(x: &[f64]) -> Result<Self, Error> {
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
            rows: x.len(),
            series: Vec::new(),
        })
    }

    /// Adds a series with one finite value per row.
    pub fn add_series(
        &mut self,
        values: &'a [f64],
        interpolation: Interpolation,
    ) -> Result<SeriesId, Error> {
        if values.len() != self.rows {
            return Err(Error::LengthMismatch {
                expected: self.rows,
                actual: values.len(),
            });
        }
        if let Some(row) = values.iter().position(|value| !value.is_finite()) {
            return Err(Error::NonFiniteValue { row });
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
    /// The first and last row are always kept, and so are both rows around
    /// every change in a [`StepAfter`](Interpolation::StepAfter) series.
    pub fn sample(&self, options: &SampleOptions) -> Result<Selection, Error> {
        let mut indices = vec![0, self.rows - 1];
        for series in &self.series {
            if series.interpolation == Interpolation::StepAfter {
                indices.extend(change_indices(series.values));
            }
        }
        for &(upper, lower) in &options.above {
            let (upper, lower) = (self.series(upper)?, self.series(lower)?);
            indices.extend(crossing_indices(upper, lower));
            indices.extend(peak_indices(upper, lower));
        }
        indices.sort_unstable();
        indices.dedup();

        Ok(Selection { indices })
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
}
