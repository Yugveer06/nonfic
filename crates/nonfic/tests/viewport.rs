use nonfic::{
    Dataset, Error,
    Interpolation::{Linear, StepAfter},
    Overflow, SampleOptions,
};

const NAN: f64 = f64::NAN;

#[test]
fn brackets_segments_crossing_the_viewport_edges() {
    let x = [0.0, 10.0, 20.0, 30.0, 40.0, 50.0];
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], Linear)
        .unwrap();

    assert_eq!(
        data.sample(&SampleOptions::new().x_range(20.0, 40.0))
            .unwrap()
            .indices,
        [2, 4]
    );

    assert_eq!(
        data.sample(&SampleOptions::new().x_range(15.0, 35.0))
            .unwrap()
            .indices,
        [1, 2, 3, 4]
    );
    assert_eq!(
        data.sample(&SampleOptions::new().x_range(20.0, 35.0))
            .unwrap()
            .indices,
        [2, 3, 4]
    );
    assert_eq!(
        data.sample(&SampleOptions::new().x_range(15.0, 30.0))
            .unwrap()
            .indices,
        [1, 2, 3]
    );

    assert_eq!(
        data.sample(&SampleOptions::new().x_range(12.0, 18.0))
            .unwrap()
            .indices,
        [1, 2]
    );

    // A tent inside [0.5, 1.5] must not drop row 1, which anchors both crossing edges.
    let mut tent = Dataset::new(&[0.0, 1.0, 2.0]).unwrap();
    tent.add_series(&[0.0, 10.0, 0.0], Linear).unwrap();
    assert_eq!(
        tent.sample(&SampleOptions::new().x_range(0.5, 1.5))
            .unwrap()
            .indices,
        [0, 1, 2]
    );

    // Interior row 2 can still be dropped when both crossing segments [0, 1] and [3, 4] stay intact.
    let mut valley = Dataset::new(&[0.0, 1.0, 2.0, 3.0, 4.0]).unwrap();
    valley
        .add_series(&[0.0, 10.0, 5.0, 10.0, 0.0], Linear)
        .unwrap();
    assert_eq!(
        valley
            .sample(&SampleOptions::new().x_range(0.5, 3.5))
            .unwrap()
            .indices,
        [0, 1, 3, 4]
    );
}

#[test]
fn point_ranges_and_single_row_datasets() {
    let x = [0.0, 10.0, 20.0];
    let data = Dataset::new(&x).unwrap();
    assert_eq!(
        data.sample(&SampleOptions::new().x_range(10.0, 10.0))
            .unwrap()
            .indices,
        [1]
    );
    assert_eq!(
        data.sample(&SampleOptions::new().x_range(12.0, 12.0))
            .unwrap()
            .indices,
        [1, 2]
    );

    let single = Dataset::new(&[5.0]).unwrap();
    assert_eq!(
        single
            .sample(&SampleOptions::new().x_range(5.0, 5.0))
            .unwrap()
            .indices,
        [0]
    );
    assert_eq!(
        single
            .sample(&SampleOptions::new().x_range(0.0, 10.0))
            .unwrap()
            .indices,
        [0]
    );
    let outside = single
        .sample(&SampleOptions::new().x_range(6.0, 10.0))
        .unwrap();
    assert!(outside.indices.is_empty());
    assert!(!outside.budget_exceeded);
}

#[test]
fn disjoint_ranges_return_empty_selection_even_with_zero_budget() {
    let mut data = Dataset::new(&[10.0, 20.0, 30.0]).unwrap();
    data.add_series(&[1.0, 2.0, 3.0], Linear).unwrap();

    for (start, end) in [(0.0, 9.0), (31.0, 40.0)] {
        let selection = data
            .sample(&SampleOptions::new().x_range(start, end).max_points(0))
            .unwrap();
        assert!(selection.indices.is_empty());
        assert!(!selection.budget_exceeded);
    }
}

#[test]
fn outside_neighbors_count_toward_budget_and_overflow() {
    let x = [0.0, 10.0, 20.0, 30.0, 40.0];
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&[0.0, 1.0, 2.0, 3.0, 4.0], Linear).unwrap();

    let fits = SampleOptions::new().x_range(15.0, 25.0).max_points(3);
    let selection = data.sample(&fits).unwrap();
    assert_eq!(selection.indices, [1, 2, 3]);
    assert!(!selection.budget_exceeded);

    let short = SampleOptions::new().x_range(15.0, 25.0).max_points(2);
    assert_eq!(
        data.sample(&short),
        Err(Error::BudgetTooSmall {
            required: 3,
            max_points: 2,
        })
    );

    let expanded = data.sample(&short.overflow(Overflow::Expand)).unwrap();
    assert_eq!(expanded.indices, [1, 2, 3]);
    assert!(expanded.budget_exceeded);
}

#[test]
fn ignores_preserved_rows_outside_the_active_viewport() {
    let x = [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0];
    let data = Dataset::new(&x).unwrap();

    let off_screen_only = SampleOptions::new()
        .preserve_rows(&[0, 6])
        .x_range(15.0, 45.0)
        .max_points(4);
    let selection = data.sample(&off_screen_only).unwrap();
    assert_eq!(selection.indices, [1, 2, 4, 5]);
    assert!(!selection.budget_exceeded);

    let with_interior = SampleOptions::new()
        .preserve_rows(&[0, 3, 6])
        .x_range(15.0, 45.0)
        .max_points(5);
    let selection = data.sample(&with_interior).unwrap();
    assert_eq!(selection.indices, [1, 2, 3, 4, 5]);
    assert!(!selection.budget_exceeded);
}

#[test]
fn preserves_events_and_gaps_inside_viewport_while_ignoring_earlier_ones() {
    let x = [0.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0];
    let speed = [95.0, 60.0, 60.0, 90.0, 95.0, 85.0, 60.0, 99.0];
    let limit = [80.0, 80.0, 80.0, 80.0, 80.0, 80.0, 80.0, 80.0];
    let gear = [1.0, 2.0, 2.0, 2.0, 3.0, 3.0, 3.0, 4.0];

    let mut data = Dataset::new(&x).unwrap();
    let speed = data.add_series(&speed, Linear).unwrap();
    let limit = data.add_series(&limit, StepAfter).unwrap();
    let gear = data.add_series(&gear, StepAfter).unwrap();

    let options = SampleOptions::new()
        .preserve_above(speed, limit)
        .preserve_changes(gear)
        .x_range(25.0, 55.0);
    assert_eq!(data.sample(&options).unwrap().indices, [2, 3, 4, 5, 6]);
}

#[test]
fn preserves_crossing_on_a_bracketing_edge_segment_and_nearby_gap() {
    let x = [0.0, 10.0, 20.0, 30.0, 40.0];
    let speed = [60.0, 90.0, 70.0, NAN, 95.0];
    let limit = [80.0; 5];

    let mut data = Dataset::new(&x).unwrap();
    let speed = data.add_series(&speed, Linear).unwrap();
    let limit = data.add_series(&limit, Linear).unwrap();

    let options = SampleOptions::new()
        .preserve_above(speed, limit)
        .x_range(12.0, 35.0);
    assert_eq!(data.sample(&options).unwrap().indices, [1, 2, 3, 4]);
}

#[test]
fn outside_peaks_do_not_suppress_visible_peaks() {
    let x = [0.0, 1.0, 2.0, 3.0, 4.0];
    let mut data = Dataset::new(&x).unwrap();
    let upper = data
        .add_series(&[100.0, 1.0, 5.0, 1.0, 100.0], Linear)
        .unwrap();
    let lower = data.add_series(&[0.0; 5], Linear).unwrap();

    let base = SampleOptions::new()
        .preserve_above(upper, lower)
        .x_range(0.99, 3.01);
    assert_eq!(data.sample(&base).unwrap().indices, [0, 1, 2, 3, 4]);

    let wide_x = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
    let mut wide = Dataset::new(&wide_x).unwrap();
    let upper = wide
        .add_series(&[100.0, 1.0, 2.0, 8.0, 3.0, 1.0, 100.0], Linear)
        .unwrap();
    let lower = wide.add_series(&[0.0; 7], Linear).unwrap();
    let selection = wide
        .sample(
            &SampleOptions::new()
                .preserve_above(upper, lower)
                .x_range(0.99, 5.01),
        )
        .unwrap();
    assert_eq!(selection.indices, [0, 1, 3, 5, 6]);
}

#[test]
fn off_screen_neighbors_do_not_shadow_visible_fill_extremes() {
    let x = [0.0, 10.0, 11.0, 12.0, 13.0, 14.0, 20.0];
    let y = [-1000.0, 5.0, 1.0, 8.0, 3.0, 6.0, 1000.0];

    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&y, Linear).unwrap();

    let selection = data
        .sample(&SampleOptions::new().x_range(9.5, 14.5).max_points(6))
        .unwrap();
    assert_eq!(selection.indices, [0, 1, 2, 3, 5, 6]);
}

#[test]
fn on_edge_protected_row_satisfies_visible_fill_extreme_for_free() {
    let x = [0.0, 10.0, 11.0, 12.0, 13.0, 14.0, 20.0];
    let y = [-1000.0, 1.0, 1.0, 8.0, 3.0, 6.0, 1000.0];

    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&y, Linear).unwrap();

    // x=10.0 is inside [10.0, 14.0], so row 1 is protected and satisfies the min
    // tie with row 2 for free, leaving the 1 spare slot for max at row 3.
    let selection = data
        .sample(&SampleOptions::new().x_range(10.0, 14.0).max_points(3))
        .unwrap();
    assert_eq!(selection.indices, [1, 3, 5]);
}

#[test]
fn wide_x_range_matches_full_dataset_selection() {
    let x = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
    let y = [0.0, 5.0, -3.0, 2.0, 1.0, 9.0, -4.0, 3.0, 2.0, 0.0];

    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&y, Linear).unwrap();

    let full = data.sample(&SampleOptions::new().max_points(6)).unwrap();
    let wide = data
        .sample(&SampleOptions::new().x_range(-1000.0, 1000.0).max_points(6))
        .unwrap();
    assert_eq!(wide, full);
}

#[test]
fn a_range_that_fits_the_budget_is_kept_whole_when_the_dataset_is_not() {
    let x: Vec<f64> = (0..20).map(f64::from).collect();
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&[1.0; 20], Linear).unwrap();

    let fits = SampleOptions::new().x_range(5.0, 10.0).max_points(6);
    assert_eq!(data.sample(&fits).unwrap().indices, [5, 6, 7, 8, 9, 10]);

    let short = SampleOptions::new().x_range(5.0, 10.0).max_points(5);
    assert_eq!(data.sample(&short).unwrap().indices, [5, 10]);
}
