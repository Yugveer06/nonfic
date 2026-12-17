use std::ops::RangeInclusive;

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

    fn drawn_at(&self, position: f64, kept: &[usize]) -> f64 {
        let next = kept.partition_point(|&kept_row| (kept_row as f64) < position);
        if next < kept.len() && kept[next] as f64 == position {
            return self.values[kept[next]];
        }
        let (start, end) = (kept[next - 1], kept[next]);
        if self.values[start].is_nan() || self.values[end].is_nan() {
            return NAN;
        }
        if self.interpolation == StepAfter {
            return self.values[start];
        }
        let rise = self.values[end] - self.values[start];
        self.values[start] + rise * (position - start as f64) / (end - start) as f64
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
    start: f64,
    end: f64,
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

    let mut previous: Option<(f64, f64)> = None;
    let mut advance = |position: f64, gap_before: Option<f64>, gap: f64| {
        if let Some((previous_position, previous_gap)) = previous {
            let before = gap_before.unwrap_or(gap);
            if !previous_gap.is_nan() && !before.is_nan() && (previous_gap > 0.0) != (before > 0.0)
            {
                let crossing = previous_position
                    + (position - previous_position) * previous_gap / (previous_gap - before);
                visit(crossing, 0.0);
            }
            if gap_before.is_some() {
                visit(position, before);
            }
        }
        visit(position, gap);
        previous = Some((position, gap));
    };

    let first_in = (0..ROWS).find(|&row| row as f64 >= start).unwrap_or(ROWS);
    let after_in = (0..ROWS)
        .rfind(|&row| row as f64 <= end)
        .map_or(0, |row| row + 1);
    if start < first_in as f64 {
        advance(
            start,
            None,
            upper.drawn_at(start, kept) - lower.drawn_at(start, kept),
        );
    }
    for row in first_in..after_in {
        let position = row as f64;
        let has_previous = row > first_in || start < first_in as f64;
        let gap_before =
            has_previous.then(|| upper.drawn_before(row, kept) - lower.drawn_before(row, kept));
        let gap = upper.drawn_at(position, kept) - lower.drawn_at(position, kept);
        advance(position, gap_before, gap);
    }
    if after_in == 0 || ((after_in - 1) as f64) < end {
        advance(
            end,
            None,
            upper.drawn_at(end, kept) - lower.drawn_at(end, kept),
        );
    }
    stretches.extend(current);
    stretches
}

fn same_drawing<const ROWS: usize>(
    line: &Line<ROWS>,
    original: &[usize],
    kept: &[usize],
    mut rows: RangeInclusive<usize>,
) -> bool {
    rows.all(|row| {
        let position = row as f64;
        let (before, after) = (
            line.drawn_at(position, original),
            line.drawn_at(position, kept),
        );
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
    let last_x = (ROWS - 1) as f64;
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

            let original = stretches_above(&upper, &lower, &all_rows, 0.0, last_x);
            assert!(
                same_drawing(&upper, &all_rows, &kept, 0..=ROWS - 1)
                    && same_drawing(&lower, &all_rows, &kept, 0..=ROWS - 1),
                "a segment spans a missing row: upper {:?}, lower {:?}, kept {kept:?}",
                upper.values,
                lower.values,
            );
            assert_eq!(
                stretches_above(&upper, &lower, &kept, 0.0, last_x),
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
                    same_drawing(&upper, &all_rows, &filled, 0..=ROWS - 1)
                        && same_drawing(&lower, &all_rows, &filled, 0..=ROWS - 1),
                    "budget {max_points}: a segment spans a missing row: upper {:?}, lower {:?}, filled {filled:?}",
                    upper.values,
                    lower.values,
                );
                assert_eq!(
                    stretches_above(&upper, &lower, &filled, 0.0, last_x),
                    original,
                    "budget {max_points}: upper {:?} {upper_interpolation:?}, lower {:?} {lower_interpolation:?}, filled {filled:?}",
                    upper.values,
                    lower.values,
                );
                filled_extra += usize::from(filled.len() > kept.len());
            }
            changed_by_endpoints_alone += usize::from(
                stretches_above(&upper, &lower, &[0, ROWS - 1], 0.0, last_x) != original,
            );
        }
    }

    assert!(reduced > 0);
    assert!(filled_extra > 0);
    assert!(changed_by_endpoints_alone > 0);
}

#[test]
fn every_stretch_above_is_redrawn_exactly_in_a_viewport() {
    const ROWS: usize = 5;
    let x: [f64; ROWS] = std::array::from_fn(|row| row as f64);
    let mut filled_extra = 0;

    for levels in [&[0.0, SCALE, 2.0 * SCALE][..], &[0.0, SCALE, NAN][..]] {
        let base = levels.len();
        for (start, end, window) in [
            (0.5, 3.5, 0..=4),
            (1.0, 3.0, 1..=3),
            (1.5, 3.0, 1..=3),
            (0.5, 4.0, 0..=4),
        ] {
            let all_rows: Vec<usize> = window.clone().collect();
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
                    let options = SampleOptions::new()
                        .preserve_above(upper_id, lower_id)
                        .x_range(start, end);
                    let kept = data.sample(&options).unwrap().indices;
                    let original = stretches_above(&upper, &lower, &all_rows, start, end);

                    let check = |selected: &[usize], budget: Option<usize>| {
                        for edge in [start, end] {
                            assert_eq!(
                                upper.drawn_at(edge, selected).to_bits(),
                                upper.drawn_at(edge, &all_rows).to_bits(),
                                "range ({start}, {end}), budget {budget:?}: upper edge {edge} differs: {selected:?}"
                            );
                            assert_eq!(
                                lower.drawn_at(edge, selected).to_bits(),
                                lower.drawn_at(edge, &all_rows).to_bits(),
                                "range ({start}, {end}), budget {budget:?}: lower edge {edge} differs: {selected:?}"
                            );
                        }
                        assert!(
                            same_drawing(&upper, &all_rows, selected, window.clone())
                                && same_drawing(&lower, &all_rows, selected, window.clone()),
                            "range ({start}, {end}), budget {budget:?}: a segment spans a missing row: {selected:?}"
                        );
                        assert_eq!(
                            stretches_above(&upper, &lower, selected, start, end),
                            original,
                            "range ({start}, {end}), budget {budget:?}: upper {:?} {upper_interpolation:?}, lower {:?} {lower_interpolation:?}, selected {selected:?}",
                            upper.values,
                            lower.values,
                        );
                    };

                    check(&kept, None);
                    for max_points in (kept.len() + 1)..all_rows.len() {
                        let filled = data
                            .sample(&options.clone().max_points(max_points))
                            .unwrap()
                            .indices;
                        assert!(filled.len() <= max_points);
                        check(&filled, Some(max_points));
                        filled_extra += usize::from(filled.len() > kept.len());
                    }
                }
            }
        }
    }

    assert!(filled_extra > 0);
}
