use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::Interpolation;
use crate::dataset::Window;
use crate::events::Series;

/// Uneven splits could otherwise scan the window once per added row.
const MAX_SCANS: u64 = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
enum RowState {
    Unkept,
    Protected,
    Fill,
}

pub(crate) fn fill_indices(
    x: &[f64],
    series: &[Series<'_>],
    window: Window,
    protected: &[usize],
    max_points: usize,
) -> Vec<usize> {
    let mut states = vec![RowState::Unkept; window.hi - window.lo + 1];
    for &row in protected {
        states[row - window.lo] = RowState::Protected;
    }

    let mut remaining = max_points - protected.len();
    let in_range_x = &x[window.first_in..window.after_in];
    let bucket_count = (remaining / (2 * series.len())).max(1);
    let mut start = window.first_in;
    for bucket in in_range_x.chunk_by(same_bucket(in_range_x, bucket_count)) {
        let end = start + bucket.len();
        for Series { values, .. } in series {
            if remaining == 0 {
                break;
            }
            let present = |row: &usize| !values[*row].is_nan();
            let minimum = extreme_row(&states, window.lo, (start..end).filter(present), |a, b| {
                values[a] < values[b]
            });
            let maximum = extreme_row(&states, window.lo, (start..end).filter(present), |a, b| {
                values[a] > values[b]
            });
            let (Some(minimum), Some(maximum)) = (minimum, maximum) else {
                continue;
            };
            if values[minimum] == values[maximum] {
                continue;
            }
            for row in [minimum, maximum] {
                if remaining > 0 && states[row - window.lo] == RowState::Unkept {
                    states[row - window.lo] = RowState::Fill;
                    remaining -= 1;
                }
            }
        }
        start = end;
    }

    let mut rows = (window.lo..=window.hi)
        .filter(|&row| states[row - window.lo] != RowState::Unkept)
        .collect();
    if remaining > 0 {
        add_furthest_rows(x, series, window, &mut rows, remaining);
    }
    rows
}

/// Spends up to `remaining` rows where the lines drawn through `rows` are
/// furthest from the data.
fn add_furthest_rows(
    x: &[f64],
    series: &[Series<'_>],
    window: Window,
    rows: &mut Vec<usize>,
    mut remaining: usize,
) {
    let series: Vec<ScaledSeries> = series
        .iter()
        .filter_map(|series| ScaledSeries::new(series, window))
        .collect();
    let mut stretches: BinaryHeap<Stretch> = rows
        .windows(2)
        .filter_map(|ends| furthest_row(x, &series, ends[0], ends[1]))
        .collect();
    let mut scannable_rows = MAX_SCANS * (window.after_in - window.first_in) as u64;
    while let Some(Stretch {
        furthest: Reverse(row),
        start,
        end,
        ..
    }) = stretches.pop()
    {
        rows.push(row);
        remaining -= 1;
        if remaining == 0 {
            break;
        }
        // Rows found before the scans ran out are still worth keeping.
        let Some(left) = scannable_rows.checked_sub((end - start) as u64) else {
            continue;
        };
        scannable_rows = left;
        stretches.extend(furthest_row(x, &series, start, row));
        stretches.extend(furthest_row(x, &series, row, end));
    }
    rows.sort_unstable();
}

/// The rows between two kept rows, ordered by distance and then by the earliest
/// furthest row.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Stretch {
    /// Positive floats sort like their bits.
    distance_bits: u64,
    furthest: Reverse<usize>,
    start: usize,
    end: usize,
}

struct ScaledSeries<'a> {
    values: &'a [f64],
    interpolation: Interpolation,
    scale: f64,
    /// The scaled distance from the lowest to the highest value.
    spread: f64,
}

impl<'a> ScaledSeries<'a> {
    /// Returns nothing for a constant series, which any two rows draw exactly.
    fn new(series: &Series<'a>, window: Window) -> Option<Self> {
        let (lowest, highest) = series.values[window.first_in..window.after_in]
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), &value| {
                (low.min(value), high.max(value))
            });
        let scale = finite_scale(lowest, highest);
        (lowest < highest).then_some(Self {
            values: series.values,
            interpolation: series.interpolation,
            scale,
            spread: highest * scale - lowest * scale,
        })
    }
}

/// The row between `start` and `end` whose value is furthest from a drawn line,
/// relative to its series' spread. Returns nothing if all are exact.
fn furthest_row(
    x: &[f64],
    series: &[ScaledSeries<'_>],
    start: usize,
    end: usize,
) -> Option<Stretch> {
    let between = start + 1..end;
    if between.is_empty() {
        return None;
    }
    let x_scale = finite_scale(x[start], x[end]);
    let first_x = x[start] * x_scale;
    let width = x[end] * x_scale - first_x;
    let mut furthest = (0.0, Reverse(end));
    for series in series {
        let first = series.values[start] * series.scale;
        let values = series.values[between.clone()]
            .iter()
            .map(|value| value * series.scale);
        let (distance, offset) = match series.interpolation {
            Interpolation::StepAfter => largest(values.map(|value| value - first)),
            Interpolation::Linear => {
                let rise = series.values[end] * series.scale - first;
                // Rounding moves a straight line by up to twice `EPSILON`.
                let rounding = 4.0 * f64::EPSILON * rise.abs();
                largest(values.zip(&x[between.clone()]).map(|(value, &x)| {
                    let difference = value - (first + rise * ((x * x_scale - first_x) / width));
                    if difference.abs() > rounding {
                        difference
                    } else {
                        0.0
                    }
                }))
            }
        };
        if distance == 0.0 {
            continue;
        }
        // The division can underflow to zero, which would mean an exact line.
        let relative = (distance / series.spread).max(f64::from_bits(1));
        let candidate = (relative, Reverse(between.start + offset));
        if candidate > furthest {
            furthest = candidate;
        }
    }
    let (distance, furthest) = furthest;
    (distance > 0.0).then_some(Stretch {
        distance_bits: distance.to_bits(),
        furthest,
        start,
        end,
    })
}

/// The largest absolute difference and its first position.
fn largest(differences: impl Iterator<Item = f64>) -> (f64, usize) {
    let mut largest = (0.0, 0);
    for (position, difference) in differences.enumerate() {
        if difference.abs() > largest.0 {
            largest = (difference.abs(), position);
        }
    }
    largest
}

/// Halves values whose difference would overflow.
fn finite_scale(low: f64, high: f64) -> f64 {
    if (high - low).is_finite() { 1.0 } else { 0.5 }
}

fn same_bucket(x: &[f64], bucket_count: usize) -> impl Fn(&f64, &f64) -> bool {
    let (first, last) = (x[0], x[x.len() - 1]);
    let count = bucket_count as f64;
    // Multiplying before dividing keeps rows on a bucket boundary in the right
    // bucket, but the product can overflow.
    let scale = if ((last - first) * count).is_finite() {
        1.0
    } else {
        0.25 / count
    };
    let distance = move |x: f64| x * scale - first * scale;
    let span = distance(last);
    let bucket_of = move |x: f64| ((distance(x) * count / span) as usize).min(bucket_count - 1);
    move |&left, &right| bucket_of(left) == bucket_of(right)
}

fn extreme_row(
    states: &[RowState],
    lo: usize,
    rows: impl Iterator<Item = usize>,
    beats: impl Fn(usize, usize) -> bool,
) -> Option<usize> {
    let is_protected = |row: usize| states[row - lo] == RowState::Protected;
    let mut best: Option<usize> = None;
    for row in rows {
        let Some(current) = best else {
            best = Some(row);
            continue;
        };
        let wins_tie = is_protected(row) && !is_protected(current) && !beats(current, row);
        if beats(row, current) || wins_tie {
            best = Some(row);
        }
    }
    best
}
