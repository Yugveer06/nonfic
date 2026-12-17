use nonfic::{Dataset, Interpolation::Linear, SampleOptions};

#[test]
fn unevenly_spaced_x_uses_x_intervals_not_row_counts() {
    let x = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 90.0, 100.0];
    let values = [5.0, 1.0, 2.0, 10.0, 5.0, 0.0, 20.0, 5.0, 8.0, 5.0];

    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&values, Linear).unwrap();

    // Protected = [0, 9] (2), remaining = 4, S = 1 -> 2 equal-width x buckets:
    // [0, 50) covers rows 0..=7 (min at 5, max at 6);
    // [50, 100] covers rows 8..=9 (min at protected 9, max at 8).
    let selection = data.sample(&SampleOptions::new().max_points(6)).unwrap();
    assert_eq!(selection.indices, [0, 5, 6, 8, 9]);
    assert!(!selection.budget_exceeded);
}

#[test]
fn shares_buckets_across_all_series_without_dropping_any() {
    let x: [f64; 15] = std::array::from_fn(|row| row as f64);
    let a = [
        0.0, -10.0, 10.0, 0.0, 0.0, 0.0, 0.0, 0.0, -10.0, 10.0, 0.0, 0.0, 0.0, 0.0, 0.0,
    ];
    let b = [
        0.0, 0.0, 0.0, -20.0, 20.0, 0.0, 0.0, 0.0, 0.0, 0.0, -20.0, 20.0, 0.0, 0.0, 0.0,
    ];
    let c = [
        0.0, 0.0, 0.0, 0.0, 0.0, -30.0, 30.0, 0.0, 0.0, 0.0, 0.0, 0.0, -30.0, 30.0, 0.0,
    ];

    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&a, Linear).unwrap();
    data.add_series(&b, Linear).unwrap();
    data.add_series(&c, Linear).unwrap();

    // Options mention no series; S = 3 still includes all three series.
    // max_points = 14 -> remaining = 12, bucket_count = 12 / 6 = 2.
    let two_buckets = data.sample(&SampleOptions::new().max_points(14)).unwrap();
    assert_eq!(
        two_buckets.indices,
        [0, 1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 13, 14]
    );

    // max_points = 13 -> remaining = 11, bucket_count = 11 / 6 = 1:
    // fewer buckets rather than dropping series c.
    let one_bucket = data.sample(&SampleOptions::new().max_points(13)).unwrap();
    assert_eq!(one_bucket.indices, [0, 1, 2, 3, 4, 5, 6, 14]);
}

#[test]
fn small_budget_uses_one_bucket_in_series_and_min_max_order() {
    let x: [f64; 10] = std::array::from_fn(|row| row as f64);
    let s0 = [0.0, 0.0, 1.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 0.0];
    let s1 = [0.0, 0.0, 0.0, 2.0, 0.0, 0.0, -2.0, 0.0, 0.0, 0.0];
    let s2 = [0.0, 0.0, 0.0, 0.0, 3.0, 0.0, 0.0, -3.0, 0.0, 0.0];

    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&s0, Linear).unwrap();
    data.add_series(&s1, Linear).unwrap();
    data.add_series(&s2, Linear).unwrap();

    // Candidate order: s0 min (5), s0 max (2), s1 min (6), s1 max (3), s2 min (7), s2 max (4).
    let expected = [
        (3, vec![0, 5, 9]),
        (4, vec![0, 2, 5, 9]),
        (5, vec![0, 2, 5, 6, 9]),
        (6, vec![0, 2, 3, 5, 6, 9]),
        (7, vec![0, 2, 3, 5, 6, 7, 9]),
    ];
    for (max_points, want) in expected {
        let selection = data
            .sample(&SampleOptions::new().max_points(max_points))
            .unwrap();
        assert_eq!(selection.indices, want, "max_points={max_points}");
    }
}

#[test]
fn protected_row_satisfies_extreme_for_free_even_on_late_tie() {
    let x: [f64; 7] = std::array::from_fn(|row| row as f64);
    // Min 1.0 appears at unprotected row 1 and protected row 4.
    let s0 = [5.0, 1.0, 9.0, 5.0, 1.0, 5.0, 5.0];
    let s1 = [5.0, 5.0, 5.0, 8.0, 5.0, 5.0, 5.0];

    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&s0, Linear).unwrap();
    data.add_series(&s1, Linear).unwrap();

    let options = SampleOptions::new().preserve_rows(&[4]).max_points(4);
    // Protected = [0, 4, 6], remaining = 1.
    // s0 min is satisfied for free by protected row 4 (not row 1),
    // leaving budget for s0 max (row 2).
    let selection = data.sample(&options).unwrap();
    assert_eq!(selection.indices, [0, 2, 4, 6]);
}

#[test]
fn earliest_row_wins_unprotected_ties_and_shared_row_counts_once() {
    let x: [f64; 7] = std::array::from_fn(|row| row as f64);
    let tied = [5.0, 1.0, 1.0, 9.0, 9.0, 5.0, 5.0];

    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&tied, Linear).unwrap();
    let selection = data.sample(&SampleOptions::new().max_points(4)).unwrap();
    assert_eq!(selection.indices, [0, 1, 3, 6]);

    // Row 2 is both s0's max and s1's min, so it counts once toward remaining = 2.
    let s0 = [5.0, 5.0, 9.0, 5.0, 5.0, 5.0, 5.0];
    let s1 = [5.0, 5.0, 1.0, 8.0, 5.0, 5.0, 5.0];
    let mut shared_data = Dataset::new(&x).unwrap();
    shared_data.add_series(&s0, Linear).unwrap();
    shared_data.add_series(&s1, Linear).unwrap();

    let selection = shared_data
        .sample(&SampleOptions::new().max_points(4))
        .unwrap();
    assert_eq!(selection.indices, [0, 2, 3, 6]);

    // When s1's min ties between unkept row 1 and earlier-fill row 2, earliest wins.
    let s1_tied = [5.0, 1.0, 1.0, 8.0, 5.0, 5.0, 5.0];
    let mut tied_with_fill = Dataset::new(&x).unwrap();
    tied_with_fill.add_series(&s0, Linear).unwrap();
    tied_with_fill.add_series(&s1_tied, Linear).unwrap();

    let selection = tied_with_fill
        .sample(&SampleOptions::new().max_points(5))
        .unwrap();
    assert_eq!(selection.indices, [0, 1, 2, 3, 6]);
}

#[test]
fn budget_is_never_exceeded_and_zero_remaining_adds_nothing() {
    let x: [f64; 9] = std::array::from_fn(|row| row as f64);
    let s0 = [0.0, 4.0, -3.0, 8.0, -1.0, 6.0, -7.0, 2.0, 0.0];
    let s1 = [1.0, -2.0, 5.0, -4.0, 9.0, -6.0, 3.0, -8.0, 1.0];

    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&s0, Linear).unwrap();
    data.add_series(&s1, Linear).unwrap();

    // Protected = [0, 3, 8], remaining = 0 -> adds nothing.
    let zero_remaining = data
        .sample(&SampleOptions::new().preserve_rows(&[3]).max_points(3))
        .unwrap();
    assert_eq!(zero_remaining.indices, [0, 3, 8]);
    assert!(!zero_remaining.budget_exceeded);

    for max_points in 2..=9 {
        let selection = data
            .sample(&SampleOptions::new().max_points(max_points))
            .unwrap();
        assert!(selection.indices.len() <= max_points);
        assert!(!selection.budget_exceeded);
        assert!(selection.indices.windows(2).all(|pair| pair[0] < pair[1]));
    }

    // Empty interior bucket leaves spare budget unused (no second pass).
    let sparse_x = [0.0, 1.0, 2.0, 3.0, 4.0, 97.0, 98.0, 99.0, 100.0];
    let sparse_y = [0.0, 10.0, 2.0, 3.0, 4.0, 5.0, 6.0, 20.0, 0.0];
    let mut sparse = Dataset::new(&sparse_x).unwrap();
    sparse.add_series(&sparse_y, Linear).unwrap();
    let selection = sparse.sample(&SampleOptions::new().max_points(8)).unwrap();
    assert_eq!(selection.indices, [0, 1, 7, 8]);
}

#[test]
fn extreme_x_range_assigns_buckets_without_overflow() {
    let x = [
        -1e308, -0.75e308, -0.25e308, 0.25e308, 0.5e308, 0.75e308, 1e308,
    ];
    let y = [0.0, 10.0, -5.0, 20.0, 1.0, -8.0, 0.0];

    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&y, Linear).unwrap();

    // Protected = [0, 6], remaining = 4, S = 1 -> 2 buckets split at 0.0:
    // negative bucket picks min at 2, max at 1; positive bucket picks min at 5, max at 3.
    let selection = data.sample(&SampleOptions::new().max_points(6)).unwrap();
    assert_eq!(selection.indices, [0, 1, 2, 3, 5, 6]);
}

#[test]
fn bucket_boundaries_do_not_depend_on_the_x_unit() {
    let smallest = f64::from_bits(1);
    let largest = 2.0_f64.powi(1020);
    let values: [f64; 11] = std::array::from_fn(|row| row as f64);

    for unit in [smallest, 1.0, largest] {
        let x = values.map(|value| value * unit);
        let mut data = Dataset::new(&x).unwrap();
        data.add_series(&values, Linear).unwrap();

        // Four buckets split at 2.5, 5 and 7.5 units.
        let selection = data.sample(&SampleOptions::new().max_points(10)).unwrap();
        assert_eq!(selection.indices, [0, 2, 3, 4, 5, 7, 8, 10], "unit {unit}");
    }
}

#[test]
fn a_row_on_a_bucket_boundary_starts_the_next_bucket() {
    let x: [f64; 122] = std::array::from_fn(|row| row as f64);
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&x, Linear).unwrap();

    // 55 buckets put five in every 11 rows: 0..=2, 3..=4, 5..=6, 7..=8, 9..=10.
    // Only the middle of each three-row bucket is dropped. The last row joins
    // 119 and 120.
    let expected: Vec<usize> = (0..=121)
        .filter(|row| row % 11 != 1 && *row != 120)
        .collect();
    let selection = data.sample(&SampleOptions::new().max_points(112)).unwrap();
    assert_eq!(selection.indices, expected);
}
