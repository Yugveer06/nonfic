use std::ops::Range;

use crate::Interpolation;

#[derive(Clone, Debug)]
pub(crate) struct Series<'a> {
    pub(crate) values: &'a [f64],
    pub(crate) interpolation: Interpolation,
}

impl Series<'_> {
    pub(crate) fn slice(&self, rows: Range<usize>) -> Self {
        Self {
            values: &self.values[rows],
            interpolation: self.interpolation,
        }
    }

    fn value_before(&self, row: usize) -> f64 {
        match self.interpolation {
            Interpolation::Linear => self.values[row],
            Interpolation::StepAfter => self.values[row - 1],
        }
    }
}

fn is_above(upper: &Series, lower: &Series, row: usize) -> bool {
    upper.values[row] > lower.values[row]
}

fn is_above_before(upper: &Series, lower: &Series, row: usize) -> bool {
    upper.value_before(row) > lower.value_before(row)
}

fn is_present(upper: &Series, lower: &Series, row: usize) -> bool {
    !upper.values[row].is_nan() && !lower.values[row].is_nan()
}

pub(crate) fn gap_indices(values: &[f64]) -> Vec<usize> {
    let mut indices = Vec::new();
    for row in 0..values.len() {
        if !values[row].is_nan() {
            continue;
        }
        if row == 0 || !values[row - 1].is_nan() {
            indices.extend(row.checked_sub(1));
            indices.push(row);
        }
        if values.get(row + 1).is_some_and(|next| !next.is_nan()) {
            indices.push(row + 1);
        }
    }
    indices
}

pub(crate) fn extreme_indices(values: &[f64], is_kept: impl Fn(usize) -> bool) -> Vec<usize> {
    let mut minimum: Option<usize> = None;
    let mut maximum: Option<usize> = None;
    for (row, &value) in values.iter().enumerate() {
        if value.is_nan() {
            continue;
        }
        if minimum.is_none_or(|best| value < values[best]) {
            minimum = Some(row);
        }
        if maximum.is_none_or(|best| value > values[best]) {
            maximum = Some(row);
        }
    }

    [minimum, maximum]
        .into_iter()
        .flatten()
        .map(|earliest| {
            (0..values.len())
                .find(|&row| values[row] == values[earliest] && is_kept(row))
                .unwrap_or(earliest)
        })
        .collect()
}

pub(crate) fn change_indices(values: &[f64]) -> Vec<usize> {
    let mut indices = Vec::new();
    for row in 1..values.len() {
        let (before, after) = (values[row - 1], values[row]);
        if !before.is_nan() && !after.is_nan() && before != after {
            indices.extend([row - 1, row]);
        }
    }
    indices
}

// Crossings visible only between rows need a step, whose rows are always kept.
pub(crate) fn crossing_indices(upper: &Series, lower: &Series) -> Vec<usize> {
    let mut indices = Vec::new();
    for row in 1..upper.values.len() {
        let drawn = is_present(upper, lower, row - 1) && is_present(upper, lower, row);
        if drawn && is_above(upper, lower, row - 1) != is_above(upper, lower, row) {
            indices.extend([row - 1, row]);
        }
    }
    indices
}

pub(crate) fn peak_indices(upper: &Series, lower: &Series) -> Vec<usize> {
    let mut highest: Option<(usize, f64)> = None;
    let mut peaks = Vec::new();
    for row in 0..upper.values.len() {
        let above = is_above(upper, lower, row);
        let continues = above && row > 0 && is_above_before(upper, lower, row);
        if !continues {
            peaks.extend(highest.take().map(|(peak, _)| peak));
        }

        let gap = upper.values[row] - lower.values[row];
        if above && highest.is_none_or(|(_, height)| gap > height) {
            highest = Some((row, gap));
        }
    }
    peaks.extend(highest.map(|(peak, _)| peak));
    peaks
}
