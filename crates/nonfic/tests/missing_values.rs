use nonfic::{
    Dataset, Error,
    Interpolation::{Linear, StepAfter},
    SampleOptions,
};

const NAN: f64 = f64::NAN;

fn seconds(rows: usize) -> Vec<f64> {
    (0..rows).map(|row| row as f64).collect()
}

#[test]
fn keeps_the_rows_around_a_missing_run_and_checks_both_sides_of_the_budget() {
    let x = seconds(10);
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&[1.0, 5.0, 2.0, NAN, NAN, NAN, 3.0, 9.0, 1.0, 4.0], Linear)
        .unwrap();

    let fits = SampleOptions::new().max_points(5);
    assert_eq!(data.sample(&fits).unwrap().indices, [0, 2, 3, 6, 9]);

    let short = SampleOptions::new().max_points(4);
    assert_eq!(
        data.sample(&short),
        Err(Error::BudgetTooSmall {
            required: 5,
            max_points: 4
        })
    );
    let expanded = data
        .sample(&short.overflow(nonfic::Overflow::Expand))
        .unwrap();
    assert_eq!(expanded.indices, [0, 2, 3, 6, 9]);
    assert!(expanded.budget_exceeded);
}

#[test]
fn fill_never_spends_budget_on_a_missing_row() {
    let x = seconds(10);
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&[1.0, 5.0, 2.0, NAN, NAN, NAN, 3.0, 9.0, 1.0, 4.0], Linear)
        .unwrap();

    // The second bucket starts at the missing row 5; its extremes are rows 8 and 7.
    let selection = data.sample(&SampleOptions::new().max_points(9)).unwrap();
    assert_eq!(selection.indices, [0, 1, 2, 3, 6, 7, 8, 9]);
}

#[test]
fn a_bucket_with_only_missing_rows_gets_no_fill() {
    let x = seconds(12);
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(
        &[1.0, 5.0, 2.0, 8.0, 3.0, NAN, NAN, NAN, NAN, NAN, NAN, NAN],
        Linear,
    )
    .unwrap();

    // Two buckets: rows 0-5 and rows 6-11, the second entirely missing. Two of
    // the three rows left over go to 2 and 1, and the last has nowhere to go.
    let selection = data.sample(&SampleOptions::new().max_points(8)).unwrap();
    assert_eq!(selection.indices, [0, 1, 2, 3, 4, 5, 11]);
}

#[test]
fn a_step_change_next_to_a_missing_run_does_not_protect_the_whole_run() {
    let x = seconds(8);
    let mut data = Dataset::new(&x).unwrap();
    let gear = data
        .add_series(&[1.0, 1.0, NAN, NAN, NAN, 2.0, 3.0, 3.0], StepAfter)
        .unwrap();

    let options = SampleOptions::new().preserve_changes(gear);
    assert_eq!(
        data.sample(&options.clone().max_points(6)).unwrap().indices,
        [0, 1, 2, 5, 6, 7]
    );
    assert_eq!(
        data.sample(&options.max_points(5)),
        Err(Error::BudgetTooSmall {
            required: 6,
            max_points: 5
        })
    );
}

#[test]
fn a_present_row_between_two_missing_runs_survives() {
    let x = seconds(10);
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&[1.0, 2.0, NAN, 7.0, NAN, 3.0, 4.0, 5.0, 6.0, 8.0], Linear)
        .unwrap();

    let selection = data.sample(&SampleOptions::new().max_points(7)).unwrap();
    assert_eq!(selection.indices, [0, 1, 2, 3, 4, 5, 9]);
}

#[test]
fn keeps_the_peak_on_each_side_of_a_missing_limit() {
    let x = seconds(16);
    let speed = [
        60.0, 60.0, 60.0, 60.0, 85.0, 95.0, 88.0, 84.0, 85.0, 86.0, 99.0, 90.0, 60.0, 60.0, 60.0,
        60.0,
    ];
    let mut limit = [80.0; 16];
    limit[8] = NAN;
    let mut data = Dataset::new(&x).unwrap();
    let speed = data.add_series(&speed, Linear).unwrap();
    let limit = data.add_series(&limit, StepAfter).unwrap();

    let options = SampleOptions::new().preserve_above(speed, limit);
    assert_eq!(
        data.sample(&options.max_points(11)).unwrap().indices,
        [0, 3, 4, 5, 7, 8, 9, 10, 11, 12, 15]
    );
}

#[test]
fn does_not_invent_a_crossing_across_a_missing_run() {
    let x = seconds(10);
    let mut data = Dataset::new(&x).unwrap();
    let speed = data
        .add_series(
            &[60.0, 60.0, 60.0, 60.0, NAN, NAN, NAN, 90.0, 90.0, 60.0],
            Linear,
        )
        .unwrap();
    let limit = data.add_series(&[80.0; 10], Linear).unwrap();

    // The run's last missing row 6 is not an end of any drawn segment.
    let options = SampleOptions::new().preserve_above(speed, limit);
    assert_eq!(data.sample(&options).unwrap().indices, [0, 3, 4, 7, 8, 9]);
}
