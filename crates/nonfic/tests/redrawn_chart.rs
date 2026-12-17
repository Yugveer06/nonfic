use nonfic::{
    Dataset,
    Interpolation::{self, Linear, StepAfter},
    SampleOptions,
};

const NAN: f64 = f64::NAN;
// Divisible by every possible row distance, so interpolation is exact.
const SCALE: f64 = 12.0;

struct Line<const ROWS: usize> {
    values: [f64; ROWS],
    interpolation: Interpolation,
}

impl<const ROWS: usize> Line<ROWS> {
    fn drawn_at(&self, row: usize, kept: &[usize]) -> f64 {
        if kept.contains(&row) {
            self.values[row]
        } else {
            self.drawn_before(row, kept)
        }
    }

    fn drawn_before(&self, row: usize, kept: &[usize]) -> f64 {
        let next = kept.partition_point(|&kept_row| kept_row < row);
        let (start, end) = (kept[next - 1], kept[next]);
        if self.values[start].is_nan() || self.values[end].is_nan() {
            return NAN;
        }
        if self.interpolation == StepAfter {
            return self.values[start];
        }
        let rise = self.values[end] - self.values[start];
        self.values[start] + rise * (row - start) as f64 / (end - start) as f64
    }
}

#[derive(Debug, PartialEq)]
struct Stretch {
    start: f64,
    end: f64,
    largest_gap: f64,
}

fn stretches_above<const ROWS: usize>(
    upper: &Line<ROWS>,
    lower: &Line<ROWS>,
    kept: &[usize],
) -> Vec<Stretch> {
    let mut stretches = Vec::new();
    let mut current: Option<Stretch> = None;
    let mut visit = |position: f64, gap: f64| {
        if gap.is_nan() {
            stretches.extend(current.take());
        } else if gap > 0.0 {
            let stretch = current.get_or_insert(Stretch {
                start: position,
                end: position,
                largest_gap: gap,
            });
            stretch.end = position;
            stretch.largest_gap = stretch.largest_gap.max(gap);
        } else if let Some(stretch) = current.take() {
            stretches.push(Stretch {
                end: position,
                ..stretch
            });
        }
    };

    let mut previous_gap: Option<f64> = None;
    for row in 0..ROWS {
        let gap = upper.drawn_at(row, kept) - lower.drawn_at(row, kept);
        if let Some(previous_gap) = previous_gap {
            let gap_before = upper.drawn_before(row, kept) - lower.drawn_before(row, kept);
            let crosses = !previous_gap.is_nan()
                && !gap_before.is_nan()
                && (previous_gap > 0.0) != (gap_before > 0.0);
            let position = if crosses {
                (row - 1) as f64 + previous_gap / (previous_gap - gap_before)
            } else {
                row as f64
            };
            visit(position, gap_before);
        }
        visit(row as f64, gap);
        previous_gap = Some(gap);
    }
    stretches.extend(current);
    stretches
}

fn same_drawing<const ROWS: usize>(line: &Line<ROWS>, original: &[usize], kept: &[usize]) -> bool {
    (0..ROWS).all(|row| {
        let (before, after) = (line.drawn_at(row, original), line.drawn_at(row, kept));
        before.is_nan() == after.is_nan()
    })
}

#[test]
fn every_stretch_above_is_redrawn_exactly() {
    check_every_pair::<5>(&[0.0, SCALE, 2.0 * SCALE]);
}

#[test]
fn every_stretch_above_is_redrawn_exactly_around_missing_values() {
    check_every_pair::<5>(&[0.0, SCALE, NAN]);
    check_every_pair::<4>(&[0.0, SCALE, 2.0 * SCALE, NAN]);
}

fn check_every_pair<const ROWS: usize>(levels: &[f64]) {
    let x: [f64; ROWS] = std::array::from_fn(|row| row as f64);
    let all_rows: [usize; ROWS] = std::array::from_fn(|row| row);
    let base = levels.len();
    let mut reduced = 0;
    let mut filled_extra = 0;
    let mut changed_by_endpoints_alone = 0;

    for case in 0..base.pow(2 * ROWS as u32) {
        let value = |place: usize| levels[case / base.pow(place as u32) % base];
        for (upper_interpolation, lower_interpolation) in [
            (Linear, Linear),
            (Linear, StepAfter),
            (StepAfter, Linear),
            (StepAfter, StepAfter),
        ] {
            let upper: Line<ROWS> = Line {
                values: std::array::from_fn(value),
                interpolation: upper_interpolation,
            };
            let lower: Line<ROWS> = Line {
                values: std::array::from_fn(|row| value(ROWS + row)),
                interpolation: lower_interpolation,
            };

            let mut data = Dataset::new(&x).unwrap();
            let upper_id = data.add_series(&upper.values, upper.interpolation).unwrap();
            let lower_id = data.add_series(&lower.values, lower.interpolation).unwrap();
            let options = SampleOptions::new().preserve_above(upper_id, lower_id);
            let kept = data.sample(&options).unwrap().indices;

            let original = stretches_above(&upper, &lower, &all_rows);
            assert!(
                same_drawing(&upper, &all_rows, &kept) && same_drawing(&lower, &all_rows, &kept),
                "a segment spans a missing row: upper {:?}, lower {:?}, kept {kept:?}",
                upper.values,
                lower.values,
            );
            assert_eq!(
                stretches_above(&upper, &lower, &kept),
                original,
                "upper {:?} {upper_interpolation:?}, lower {:?} {lower_interpolation:?}, kept {kept:?}",
                upper.values,
                lower.values,
            );
            reduced += usize::from(kept.len() < ROWS);
            for max_points in (kept.len() + 1)..ROWS {
                let filled = data
                    .sample(&options.clone().max_points(max_points))
                    .unwrap()
                    .indices;
                assert!(filled.len() <= max_points);
                assert!(
                    same_drawing(&upper, &all_rows, &filled)
                        && same_drawing(&lower, &all_rows, &filled),
                    "budget {max_points}: a segment spans a missing row: upper {:?}, lower {:?}, filled {filled:?}",
                    upper.values,
                    lower.values,
                );
                assert_eq!(
                    stretches_above(&upper, &lower, &filled),
                    original,
                    "budget {max_points}: upper {:?} {upper_interpolation:?}, lower {:?} {lower_interpolation:?}, filled {filled:?}",
                    upper.values,
                    lower.values,
                );
                filled_extra += usize::from(filled.len() > kept.len());
            }
            changed_by_endpoints_alone +=
                usize::from(stretches_above(&upper, &lower, &[0, ROWS - 1]) != original);
        }
    }

    assert!(reduced > 0);
    assert!(filled_extra > 0);
    assert!(changed_by_endpoints_alone > 0);
}
