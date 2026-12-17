use std::ops::Range;

use nonfic::Reason::{Boundary, Change, Edge, Extremum, Fill, Requested};
use nonfic::{
    Dataset, Error,
    Interpolation::{self, Linear, StepAfter},
    Overflow, SampleOptions, Selection, SeriesId,
};
use proptest::collection::vec;
use proptest::option;
use proptest::prelude::*;

#[derive(Clone, Debug)]
struct Column {
    values: Vec<f64>,
    interpolation: Interpolation,
}

#[derive(Clone, Debug)]
struct Case {
    x: Vec<f64>,
    columns: Vec<Column>,
    above: Vec<(usize, usize)>,
    changes: Vec<usize>,
    extrema: Vec<usize>,
    requested: Vec<usize>,
    range: Option<(f64, f64)>,
    max_points: Option<usize>,
    overflow: Overflow,
}

#[derive(Clone, Copy)]
struct Shape {
    missing_one_in: Option<u32>,
    steps: bool,
}

const ANYTHING: Shape = Shape {
    missing_one_in: Some(8),
    steps: true,
};

const RARELY_MISSING: Shape = Shape {
    missing_one_in: Some(40),
    steps: true,
};

fn cases(shape: Shape) -> impl Strategy<Value = Case> {
    (1usize..=40, 1usize..=3, 0u8..=4).prop_flat_map(move |(rows, series, start)| {
        vec(1u8..=6, rows).prop_flat_map(move |steps| {
            let mut x = Vec::with_capacity(rows);
            let mut position = f64::from(start);
            for step in steps {
                x.push(position);
                position += f64::from(step) * 0.5;
            }
            let first = x[0];
            let quarters = ((x[rows - 1] - first) * 4.0) as u32 + 8;

            let value = match shape.missing_one_in {
                Some(one_in) => prop_oneof![
                    one_in - 1 => (0u8..=4).prop_map(f64::from),
                    1 => Just(f64::NAN),
                ]
                .boxed(),
                None => (0u8..=4).prop_map(f64::from).boxed(),
            };
            let interpolation = if shape.steps {
                prop_oneof![Just(Linear), Just(StepAfter)].boxed()
            } else {
                Just(Linear).boxed()
            };
            let column =
                (vec(value, rows), interpolation).prop_map(|(values, interpolation)| Column {
                    values,
                    interpolation,
                });
            let index = 0..series;
            let range = option::of((0..=quarters, 0..=quarters)).prop_map(move |range| {
                range.map(|(a, b)| {
                    let at = |quarter: u32| first - 1.0 + f64::from(quarter) * 0.25;
                    (at(a.min(b)), at(a.max(b)))
                })
            });
            let overflow = prop_oneof![Just(Overflow::Error), Just(Overflow::Expand)];

            (
                Just(x),
                vec(column, series),
                vec((index.clone(), index.clone()), 0..=2),
                vec(index.clone(), 0..=2),
                vec(index, 0..=2),
                vec(0..rows, 0..=3),
                range,
                option::of(0..=rows + 2),
                overflow,
            )
                .prop_map(
                    |(
                        x,
                        columns,
                        above,
                        changes,
                        extrema,
                        requested,
                        range,
                        max_points,
                        overflow,
                    )| Case {
                        x,
                        columns,
                        above,
                        changes,
                        extrema,
                        requested,
                        range,
                        max_points,
                        overflow,
                    },
                )
        })
    })
}

impl Case {
    fn sample(&self, max_points: Option<usize>, overflow: Overflow) -> Result<Selection, Error> {
        let mut data = Dataset::new(&self.x).unwrap();
        let ids: Vec<SeriesId> = self
            .columns
            .iter()
            .map(|column| {
                data.add_series(&column.values, column.interpolation)
                    .unwrap()
            })
            .collect();

        let mut options = SampleOptions::new()
            .preserve_rows(&self.requested)
            .overflow(overflow);
        for &(upper, lower) in &self.above {
            options = options.preserve_above(ids[upper], ids[lower]);
        }
        for &series in &self.changes {
            options = options.preserve_changes(ids[series]);
        }
        for &series in &self.extrema {
            options = options.preserve_extrema(ids[series]);
        }
        if let Some((start, end)) = self.range {
            options = options.x_range(start, end);
        }
        if let Some(max_points) = max_points {
            options = options.max_points(max_points);
        }
        data.sample(&options)
    }

    fn unprotected(mut self, budget: usize) -> Self {
        self.max_points = Some(budget.min(self.x.len().saturating_sub(1)).max(3));
        self.above.clear();
        self.changes.clear();
        self.extrema.clear();
        self.requested.clear();
        self
    }

    fn values(&self, series: usize) -> &[f64] {
        &self.columns[series].values
    }
}

struct Window {
    lo: usize,
    hi: usize,
    inside: Range<usize>,
}

impl Window {
    fn rows(&self) -> Range<usize> {
        self.lo..self.hi + 1
    }
}

fn window(x: &[f64], range: Option<(f64, f64)>) -> Option<Window> {
    let last = x.len() - 1;
    let Some((start, end)) = range else {
        return Some(Window {
            lo: 0,
            hi: last,
            inside: 0..x.len(),
        });
    };
    if end < x[0] || start > x[last] {
        return None;
    }
    let first_in = x.iter().position(|&value| value >= start).unwrap();
    let after_in = x.iter().rposition(|&value| value <= end).unwrap() + 1;
    Some(Window {
        lo: x.iter().rposition(|&value| value <= start).unwrap_or(0),
        hi: x.iter().position(|&value| value >= end).unwrap_or(last),
        inside: first_in..after_in.max(first_in),
    })
}

fn reasons_of(selection: &Selection, row: usize) -> Option<nonfic::Reasons> {
    let position = selection.indices.binary_search(&row).ok()?;
    Some(selection.reasons[position])
}

fn check_well_formed(
    case: &Case,
    window: &Window,
    selection: &Selection,
) -> Result<(), TestCaseError> {
    let Selection {
        indices,
        reasons,
        protected,
        budget_exceeded,
        ..
    } = selection;
    let window_rows = window.rows();

    prop_assert_eq!(indices.len(), reasons.len());
    prop_assert!(indices.windows(2).all(|pair| pair[0] < pair[1]));
    prop_assert_eq!(indices.first(), Some(&window.lo));
    prop_assert_eq!(indices.last(), Some(&window.hi));
    prop_assert!(reasons.iter().all(|reasons| !reasons.is_empty()));
    prop_assert!(
        reasons
            .iter()
            .all(|reasons| !reasons.contains(Fill) || reasons.iter().count() == 1)
    );

    prop_assert_eq!(
        *protected,
        reasons
            .iter()
            .filter(|reasons| !reasons.contains(Fill))
            .count()
    );
    prop_assert_eq!(
        *budget_exceeded,
        case.max_points
            .is_some_and(|max_points| *protected > max_points)
    );
    match case.max_points {
        None => prop_assert_eq!(indices.len(), *protected),
        Some(max_points) if *budget_exceeded => {
            prop_assert_eq!(indices.len(), *protected);
            prop_assert!(reasons.iter().all(|reasons| !reasons.contains(Fill)));
            prop_assert!(max_points < *protected);
        }
        Some(max_points) => prop_assert!(indices.len() <= max_points),
    }
    if case
        .max_points
        .is_some_and(|max_points| window_rows.len() <= max_points)
    {
        prop_assert_eq!(indices.clone(), window_rows.clone().collect::<Vec<_>>());
    }
    if case
        .max_points
        .is_some_and(|max_points| window_rows.len() > max_points)
    {
        for (&row, reasons) in indices.iter().zip(reasons) {
            if reasons.contains(Fill) {
                prop_assert!(window.inside.contains(&row));
                prop_assert!(
                    case.columns
                        .iter()
                        .any(|column| !column.values[row].is_nan())
                );
            }
        }
    }

    for &row in indices {
        let reasons = reasons_of(selection, row).unwrap();
        let edge = !window.inside.is_empty()
            && (row == window.inside.start || row == window.inside.end - 1);
        prop_assert_eq!(reasons.contains(Edge), edge, "edge reason on row {}", row);
        let boundary = (row == window.lo && window.lo < window.inside.start)
            || (row == window.hi && window.hi >= window.inside.end);
        prop_assert_eq!(
            reasons.contains(Boundary),
            boundary,
            "boundary reason on row {}",
            row
        );
        prop_assert_eq!(
            reasons.contains(Requested),
            case.requested.contains(&row) && window_rows.contains(&row),
            "requested reason on row {}",
            row
        );
    }
    for &row in &case.requested {
        if window_rows.contains(&row) {
            prop_assert!(
                indices.binary_search(&row).is_ok(),
                "requested row {} dropped",
                row
            );
        }
    }

    let step_series = case
        .changes
        .iter()
        .copied()
        .chain(case.above.iter().flat_map(|&(upper, lower)| [upper, lower]))
        .filter(|&series| case.columns[series].interpolation == StepAfter);
    for series in step_series {
        let values = case.values(series);
        for row in window.lo + 1..=window.hi {
            let (before, after) = (values[row - 1], values[row]);
            if !before.is_nan() && !after.is_nan() && before != after {
                let both_inside =
                    window.inside.contains(&(row - 1)) && window.inside.contains(&row);
                for kept in [row - 1, row] {
                    let reasons = reasons_of(selection, kept);
                    prop_assert!(
                        reasons.is_some_and(|reasons| !both_inside || reasons.contains(Change)),
                        "change between rows {} and {} dropped row {}",
                        row - 1,
                        row,
                        kept
                    );
                }
            }
        }
    }

    for column in &case.columns {
        let values = &column.values;
        for row in window_rows.clone().filter(|&row| values[row].is_nan()) {
            let run_starts = row == window.lo || !values[row - 1].is_nan();
            let run_ends = row == window.hi || !values[row + 1].is_nan();
            let mut needed = Vec::new();
            if run_starts {
                needed.push(row);
                needed.extend(row.checked_sub(1).filter(|&before| before >= window.lo));
            }
            if run_ends {
                needed.extend(Some(row + 1).filter(|&after| after <= window.hi));
            }
            for kept in needed {
                prop_assert!(
                    indices.binary_search(&kept).is_ok(),
                    "gap at row {} dropped row {}",
                    row,
                    kept
                );
            }
        }
    }

    for &series in &case.extrema {
        let present: Vec<(usize, f64)> = window
            .inside
            .clone()
            .map(|row| (row, case.values(series)[row]))
            .filter(|(_, value)| !value.is_nan())
            .collect();
        let lowest = present
            .iter()
            .map(|&(_, value)| value)
            .fold(f64::INFINITY, f64::min);
        let highest = present
            .iter()
            .map(|&(_, value)| value)
            .fold(f64::NEG_INFINITY, f64::max);
        for target in [lowest, highest]
            .into_iter()
            .filter(|value| value.is_finite())
        {
            let held = present.iter().any(|&(row, value)| {
                value == target
                    && reasons_of(selection, row).is_some_and(|reasons| reasons.contains(Extremum))
            });
            prop_assert!(
                held,
                "no kept row marks the extreme {} of series {}",
                target,
                series
            );
        }
    }

    Ok(())
}

fn check_selection(case: &Case) -> Result<(), TestCaseError> {
    let result = case.sample(case.max_points, case.overflow);
    prop_assert_eq!(result.clone(), case.sample(case.max_points, case.overflow));

    let Some(window) = window(&case.x, case.range) else {
        let selection = result.unwrap();
        prop_assert!(selection.indices.is_empty());
        prop_assert!(selection.reasons.is_empty());
        prop_assert_eq!(selection.protected, 0);
        prop_assert!(!selection.budget_exceeded);
        return Ok(());
    };

    let baseline = case.sample(None, Overflow::Error).unwrap();
    let selection = match result {
        Err(Error::BudgetTooSmall {
            required,
            max_points,
        }) => {
            prop_assert_eq!(case.overflow, Overflow::Error);
            prop_assert_eq!(Some(max_points), case.max_points);
            prop_assert_eq!(required, baseline.protected);
            prop_assert!(required > max_points);
            return Ok(());
        }
        Err(error) => return Err(TestCaseError::fail(format!("unexpected {error:?}"))),
        Ok(selection) => selection,
    };

    check_well_formed(case, &window, &selection)?;
    prop_assert_eq!(selection.protected, baseline.protected);
    for (&row, &reasons) in baseline.indices.iter().zip(&baseline.reasons) {
        prop_assert_eq!(
            reasons_of(&selection, row),
            Some(reasons),
            "protected row {}",
            row
        );
    }

    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn a_selection_keeps_what_the_options_protect(case in cases(ANYTHING)) {
        check_selection(&case)?;
    }

    #[test]
    fn spare_budget_is_spent_within_the_limit(
        case in (cases(RARELY_MISSING), 3usize..=40).prop_map(|(case, budget)| case.unprotected(budget))
    ) {
        check_selection(&case)?;
    }

    #[test]
    fn the_budget_that_fits_the_protected_rows_is_exact(case in cases(ANYTHING)) {
        let baseline = case.sample(None, Overflow::Error).unwrap();
        let protected = baseline.protected;
        prop_assume!(protected > 0);

        for overflow in [Overflow::Error, Overflow::Expand] {
            let fits = case.sample(Some(protected), overflow).unwrap();
            prop_assert!(!fits.budget_exceeded);
            prop_assert!(fits.indices.len() <= protected);
            prop_assert_eq!(fits.protected, protected);
        }

        let short = protected - 1;
        prop_assert_eq!(
            case.sample(Some(short), Overflow::Error),
            Err(Error::BudgetTooSmall { required: protected, max_points: short })
        );
        let expanded = case.sample(Some(short), Overflow::Expand).unwrap();
        prop_assert!(expanded.budget_exceeded);
        prop_assert_eq!(expanded.protected, protected);
        prop_assert_eq!(expanded.indices, baseline.indices);
        prop_assert_eq!(expanded.reasons, baseline.reasons);
    }

    #[test]
    fn linear_series_keep_every_stretch_above_and_its_peak(
        case in cases(Shape { missing_one_in: None, steps: false })
    ) {
        let Some(window) = window(&case.x, case.range) else {
            return Ok(());
        };
        let Ok(selection) = case.sample(case.max_points, case.overflow) else {
            return Ok(());
        };

        for &(upper, lower) in &case.above {
            let gap = |row: usize| case.values(upper)[row] - case.values(lower)[row];
            let peaks = |rows: &mut dyn Iterator<Item = usize>| {
                let mut peaks = Vec::new();
                let mut current: Option<f64> = None;
                for row in rows {
                    let gap = gap(row);
                    if gap > 0.0 {
                        current = Some(current.map_or(gap, |peak| peak.max(gap)));
                    } else {
                        peaks.extend(current.take());
                    }
                }
                peaks.extend(current);
                peaks
            };
            prop_assert_eq!(
                peaks(&mut selection.indices.iter().copied()),
                peaks(&mut window.rows())
            );
        }
    }
}

fn anything_f64() -> impl Strategy<Value = f64> {
    prop_oneof![
        proptest::num::f64::ANY,
        (0u8..=4).prop_map(f64::from),
        Just(f64::MAX),
        Just(f64::MIN),
        Just(f64::MIN_POSITIVE),
    ]
}

fn ordered_x() -> impl Strategy<Value = Vec<f64>> {
    vec(anything_f64(), 0..=8).prop_map(|mut x| {
        x.retain(|value| value.is_finite());
        x.sort_by(f64::total_cmp);
        x.dedup();
        x
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn arbitrary_input_is_answered_without_panicking(
        x in prop_oneof![vec(anything_f64(), 0..=8), ordered_x()],
        columns in vec((vec(anything_f64(), 0..=8), any::<bool>()), 0..=3),
        range in option::of((anything_f64(), anything_f64())),
        max_points in option::of(0usize..12),
        rows in vec(0usize..12, 0..=3),
        overflow in prop_oneof![Just(Overflow::Error), Just(Overflow::Expand)],
        extrema in any::<bool>(),
        changes in any::<bool>(),
        above in any::<bool>(),
    ) {
        let valid_x = !x.is_empty()
            && x.iter().all(|value| value.is_finite())
            && x.windows(2).all(|pair| pair[0] < pair[1]);
        let data = Dataset::new(&x);
        prop_assert_eq!(data.is_ok(), valid_x);
        let Ok(mut data) = data else {
            return Ok(());
        };

        let mut ids = Vec::new();
        for (values, step) in &columns {
            let interpolation = if *step { StepAfter } else { Linear };
            let added = data.add_series(values, interpolation);
            let valid = values.len() == x.len() && values.iter().all(|value| !value.is_infinite());
            prop_assert_eq!(added.is_ok(), valid);
            ids.extend(added);
        }

        let mut options = SampleOptions::new().preserve_rows(&rows).overflow(overflow);
        for &id in &ids {
            if extrema {
                options = options.preserve_extrema(id);
            }
            if changes {
                options = options.preserve_changes(id);
            }
        }
        if above {
            for pair in ids.windows(2) {
                options = options.preserve_above(pair[0], pair[1]);
            }
        }
        if let Some((start, end)) = range {
            options = options.x_range(start, end);
        }
        if let Some(max_points) = max_points {
            options = options.max_points(max_points);
        }

        let result = data.sample(&options);
        if range.is_some_and(|(start, end)| !start.is_finite() || !end.is_finite() || start > end) {
            prop_assert_eq!(result, Err(Error::InvalidRange));
        } else if let Some(&row) = rows.iter().find(|&&row| row >= x.len()) {
            prop_assert_eq!(result, Err(Error::RowOutOfRange { row }));
        } else {
            match result {
                Ok(selection) => {
                    prop_assert!(selection.indices.iter().all(|&row| row < x.len()));
                    prop_assert!(selection.indices.windows(2).all(|pair| pair[0] < pair[1]));
                }
                Err(Error::BudgetTooSmall { .. }) => prop_assert_eq!(overflow, Overflow::Error),
                Err(error) => return Err(TestCaseError::fail(format!("unexpected {error:?}"))),
            }
        }
    }
}
