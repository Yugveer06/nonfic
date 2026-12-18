use nonfic::Reason::{Boundary, Change, Crossing, Edge, Extremum, Fill, Gap, Peak, Requested};
use nonfic::{
    Dataset, Error,
    Interpolation::{Linear, StepAfter},
    Overflow, Reason, SampleOptions, Selection,
};

fn seconds(rows: usize) -> Vec<f64> {
    (0..rows).map(|row| row as f64).collect()
}

fn reasons_by_row(selection: &Selection) -> Vec<(usize, Vec<Reason>)> {
    assert_eq!(selection.indices.len(), selection.reasons.len());
    let reasons = selection
        .reasons
        .iter()
        .map(|reasons| reasons.iter().collect());
    selection.indices.iter().copied().zip(reasons).collect()
}

fn step_series_with_shared_rows(x: &[f64]) -> (Dataset<'_>, SampleOptions) {
    let mut data = Dataset::new(x).unwrap();
    let steps = data
        .add_series(&[1.0, 1.0, 3.0, 3.0, 3.0, 1.0], StepAfter)
        .unwrap();
    let options = SampleOptions::new()
        .preserve_changes(steps)
        .preserve_extrema(steps);
    (data, options)
}

#[test]
fn a_row_kept_for_several_reasons_appears_once_with_all_of_them() {
    let x = seconds(6);
    let (data, options) = step_series_with_shared_rows(&x);

    let selection = data.sample(&options).unwrap();

    assert_eq!(
        reasons_by_row(&selection),
        [
            (0, vec![Edge, Extremum]),
            (1, vec![Change]),
            (2, vec![Change, Extremum]),
            (4, vec![Change]),
            (5, vec![Edge, Change]),
        ]
    );
    assert_eq!(selection.protected, 5);
    assert!(!selection.budget_exceeded);
}

#[test]
fn protected_is_the_budget_that_fits_on_both_sides() {
    let x = seconds(6);
    let (data, options) = step_series_with_shared_rows(&x);

    let fits = data.sample(&options.clone().max_points(5)).unwrap();
    assert_eq!(fits.indices, [0, 1, 2, 4, 5]);
    assert_eq!(fits.protected, 5);
    assert!(!fits.budget_exceeded);

    assert_eq!(
        data.sample(&options.clone().max_points(4)),
        Err(Error::BudgetTooSmall {
            required: 5,
            max_points: 4
        })
    );

    let expanded = data
        .sample(&options.max_points(4).overflow(Overflow::Expand))
        .unwrap();
    assert_eq!(expanded.indices, [0, 1, 2, 4, 5]);
    assert_eq!(expanded.protected, 5);
    assert!(expanded.budget_exceeded);
}

#[test]
fn rows_that_only_fill_the_budget_are_marked_fill() {
    let x = seconds(10);
    let first = [5.0, 5.0, 0.0, 5.0, 5.0, 5.0, 5.0, 9.0, 5.0, 5.0];
    let second = [5.0, 5.0, 5.0, 5.0, 8.0, 2.0, 5.0, 5.0, 5.0, 5.0];
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&first, Linear).unwrap();
    data.add_series(&second, Linear).unwrap();

    let selection = data.sample(&SampleOptions::new().max_points(4)).unwrap();

    assert_eq!(
        reasons_by_row(&selection),
        [
            (0, vec![Edge]),
            (2, vec![Fill]),
            (7, vec![Fill]),
            (9, vec![Edge]),
        ]
    );
    assert_eq!(selection.protected, 2);
}

#[test]
fn a_row_filled_earlier_does_not_win_a_tie_as_if_it_were_protected() {
    let x = seconds(6);
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&[0.0, 1.0, 1.0, 9.0, 1.0, 0.0], Linear)
        .unwrap();
    data.add_series(&[5.0, 5.0, 1.0, 1.0, 5.0, 5.0], Linear)
        .unwrap();

    let selection = data.sample(&SampleOptions::new().max_points(5)).unwrap();

    assert_eq!(
        reasons_by_row(&selection),
        [
            (0, vec![Edge]),
            (2, vec![Fill]),
            (3, vec![Fill]),
            (5, vec![Edge]),
        ]
    );
}

#[test]
fn a_range_that_fits_keeps_every_row_and_marks_the_unprotected_ones_fill() {
    let x = seconds(5);
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&[0.0, 1.0, 2.0, 3.0, 4.0], Linear).unwrap();
    let options = SampleOptions::new().preserve_rows(&[2]).max_points(5);

    let selection = data.sample(&options).unwrap();

    assert_eq!(
        reasons_by_row(&selection),
        [
            (0, vec![Edge]),
            (1, vec![Fill]),
            (2, vec![Requested]),
            (3, vec![Fill]),
            (4, vec![Edge]),
        ]
    );
    assert_eq!(selection.protected, 3);
}

#[test]
fn only_rows_inside_the_range_are_edges_and_their_outside_neighbors_are_boundaries() {
    let x = seconds(6);
    let data = Dataset::new(&x).unwrap();
    let rows = |start, end| {
        let selection = data
            .sample(&SampleOptions::new().x_range(start, end))
            .unwrap();
        reasons_by_row(&selection)
    };

    assert_eq!(
        rows(1.5, 3.5),
        [
            (1, vec![Boundary]),
            (2, vec![Edge]),
            (3, vec![Edge]),
            (4, vec![Boundary]),
        ]
    );
    assert_eq!(rows(2.0, 3.0), [(2, vec![Edge]), (3, vec![Edge])]);
    assert_eq!(rows(-5.0, 0.5), [(0, vec![Edge]), (1, vec![Boundary])]);
    assert_eq!(rows(2.2, 2.8), [(2, vec![Boundary]), (3, vec![Boundary])]);
    assert_eq!(rows(2.0, 2.0), [(2, vec![Edge])]);
}

#[test]
fn a_range_that_misses_the_data_selects_nothing() {
    let x = seconds(3);
    let data = Dataset::new(&x).unwrap();

    let selection = data
        .sample(&SampleOptions::new().x_range(10.0, 11.0))
        .unwrap();

    assert!(selection.indices.is_empty());
    assert!(selection.reasons.is_empty());
    assert_eq!(selection.protected, 0);
}

#[test]
fn an_extreme_held_by_a_row_kept_only_for_another_extremum_does_not_count() {
    let x = seconds(5);
    let mut data = Dataset::new(&x).unwrap();
    let first = data.add_series(&[0.0, 0.0, 0.0, 5.0, 0.0], Linear).unwrap();
    let second = data.add_series(&[0.0, 5.0, 0.0, 5.0, 0.0], Linear).unwrap();
    let options = SampleOptions::new()
        .preserve_extrema(first)
        .preserve_extrema(second);

    let selection = data.sample(&options).unwrap();

    assert_eq!(
        reasons_by_row(&selection),
        [
            (0, vec![Edge, Extremum]),
            (1, vec![Extremum]),
            (3, vec![Extremum]),
            (4, vec![Edge]),
        ]
    );
}

#[test]
fn crossings_and_peaks_share_rows_with_each_other() {
    let x = seconds(7);
    let mut data = Dataset::new(&x).unwrap();
    let speed = data
        .add_series(&[60.0, 65.0, 70.0, 90.0, 70.0, 65.0, 60.0], Linear)
        .unwrap();
    let limit = data.add_series(&[80.0; 7], StepAfter).unwrap();

    let selection = data
        .sample(&SampleOptions::new().preserve_above(speed, limit))
        .unwrap();

    assert_eq!(
        reasons_by_row(&selection),
        [
            (0, vec![Edge]),
            (2, vec![Crossing]),
            (3, vec![Crossing, Peak]),
            (4, vec![Crossing]),
            (6, vec![Edge]),
        ]
    );
    assert_eq!(selection.protected, 5);
}

#[test]
fn a_requested_row_next_to_a_gap_keeps_both_reasons() {
    let x = seconds(5);
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&[1.0, 2.0, f64::NAN, 4.0, 5.0], Linear)
        .unwrap();

    let selection = data
        .sample(&SampleOptions::new().preserve_rows(&[3]))
        .unwrap();

    assert_eq!(
        reasons_by_row(&selection),
        [
            (0, vec![Edge]),
            (1, vec![Gap]),
            (2, vec![Gap]),
            (3, vec![Gap, Requested]),
            (4, vec![Edge]),
        ]
    );
}

#[test]
fn a_jump_into_the_first_row_of_the_range_marks_both_rows_as_changes() {
    let x = seconds(6);
    let (data, options) = step_series_with_shared_rows(&x);

    let selection = data.sample(&options.x_range(1.5, 3.5)).unwrap();

    assert_eq!(
        reasons_by_row(&selection),
        [
            (1, vec![Boundary, Change]),
            (2, vec![Edge, Change, Extremum]),
            (3, vec![Edge]),
            (4, vec![Boundary]),
        ]
    );
    let without_changes = data
        .sample(&SampleOptions::new().x_range(1.5, 3.5))
        .unwrap();
    assert_eq!(selection.indices, without_changes.indices);
    assert_eq!(selection.protected, without_changes.protected);
}

#[test]
fn a_jump_past_the_right_edge_or_beyond_both_rows_inside_is_not_a_change() {
    let x = seconds(6);
    let (data, options) = step_series_with_shared_rows(&x);

    let right = data.sample(&options.clone().x_range(2.5, 4.5)).unwrap();
    assert_eq!(
        reasons_by_row(&right),
        [
            (2, vec![Boundary]),
            (3, vec![Edge, Extremum]),
            (4, vec![Edge]),
            (5, vec![Boundary]),
        ]
    );

    let between = data.sample(&options.x_range(1.2, 1.8)).unwrap();
    assert_eq!(
        reasons_by_row(&between),
        [(1, vec![Boundary]), (2, vec![Boundary])]
    );
}

#[test]
fn only_a_protected_series_marks_a_jump_at_the_left_edge() {
    let x = seconds(6);
    let mut data = Dataset::new(&x).unwrap();
    let steps = data
        .add_series(&[1.0, 1.0, 3.0, 3.0, 3.0, 1.0], StepAfter)
        .unwrap();
    let flat = data.add_series(&[0.0; 6], Linear).unwrap();

    let unprotected = data
        .sample(&SampleOptions::new().x_range(1.5, 3.5))
        .unwrap();
    assert_eq!(
        reasons_by_row(&unprotected),
        [
            (1, vec![Boundary]),
            (2, vec![Edge]),
            (3, vec![Edge]),
            (4, vec![Boundary]),
        ]
    );

    let compared = data
        .sample(
            &SampleOptions::new()
                .preserve_above(flat, steps)
                .x_range(1.5, 3.5),
        )
        .unwrap();
    assert_eq!(
        reasons_by_row(&compared),
        [
            (1, vec![Boundary, Change]),
            (2, vec![Edge, Change]),
            (3, vec![Edge]),
            (4, vec![Boundary]),
        ]
    );
}

#[test]
fn a_gap_touching_the_range_edge_marks_the_boundary_row_beside_it() {
    let x = seconds(6);
    let nan = f64::NAN;
    let reasons = |values: &[f64]| {
        let mut data = Dataset::new(&x).unwrap();
        data.add_series(values, Linear).unwrap();
        let options = SampleOptions::new().x_range(1.5, 3.5);
        let selection = data.sample(&options).unwrap();
        assert_eq!(selection.indices, [1, 2, 3, 4]);
        assert_eq!(selection.protected, 4);
        reasons_by_row(&selection)
    };

    assert_eq!(
        reasons(&[1.0, 1.0, nan, 1.0, 1.0, 1.0]),
        [
            (1, vec![Boundary, Gap]),
            (2, vec![Edge, Gap]),
            (3, vec![Edge, Gap]),
            (4, vec![Boundary]),
        ]
    );
    assert_eq!(
        reasons(&[1.0, 1.0, 1.0, 1.0, nan, 1.0]),
        [
            (1, vec![Boundary]),
            (2, vec![Edge]),
            (3, vec![Edge, Gap]),
            (4, vec![Boundary, Gap]),
        ]
    );
}

#[test]
fn a_jump_at_the_left_edge_is_marked_whichever_side_of_the_comparison_it_is_on() {
    let x = seconds(6);
    let mut data = Dataset::new(&x).unwrap();
    let steps = data
        .add_series(&[1.0, 1.0, 3.0, 3.0, 3.0, 1.0], StepAfter)
        .unwrap();
    let flat = data.add_series(&[0.0; 6], Linear).unwrap();

    let selection = data
        .sample(
            &SampleOptions::new()
                .preserve_above(steps, flat)
                .x_range(1.5, 3.5),
        )
        .unwrap();

    assert_eq!(
        reasons_by_row(&selection),
        [
            (1, vec![Boundary, Change]),
            (2, vec![Edge, Change, Peak]),
            (3, vec![Edge]),
            (4, vec![Boundary]),
        ]
    );
}

#[test]
fn a_run_of_missing_values_that_began_before_the_range_starts_at_its_boundary_row() {
    let x = seconds(4);
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&[f64::NAN, f64::NAN, f64::NAN, 1.0], Linear)
        .unwrap();

    let selection = data
        .sample(&SampleOptions::new().x_range(1.5, 3.0))
        .unwrap();

    assert_eq!(
        reasons_by_row(&selection),
        [
            (1, vec![Boundary, Gap]),
            (2, vec![Edge]),
            (3, vec![Edge, Gap]),
        ]
    );
}
