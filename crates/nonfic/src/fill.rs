use crate::dataset::Window;
use crate::events::Series;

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
            for row in [minimum, maximum].into_iter().flatten() {
                if remaining > 0 && states[row - window.lo] == RowState::Unkept {
                    states[row - window.lo] = RowState::Fill;
                    remaining -= 1;
                }
            }
        }
        start = end;
    }

    (window.lo..=window.hi)
        .filter(|&row| states[row - window.lo] != RowState::Unkept)
        .collect()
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
