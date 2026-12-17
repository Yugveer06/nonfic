use nonfic::{
    Dataset,
    Interpolation::{self, Linear, StepAfter},
    SampleOptions,
};

type Input<'a> = (&'a [f64], Interpolation);

fn x(rows: usize) -> Vec<f64> {
    (0..rows).map(|row| row as f64).collect()
}

fn rows_alone((values, interpolation): Input) -> Vec<usize> {
    let x = x(values.len());
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(values, interpolation).unwrap();
    data.sample(&SampleOptions::new()).unwrap().indices
}

fn rows_with_changes((values, interpolation): Input) -> Vec<usize> {
    let x = x(values.len());
    let mut data = Dataset::new(&x).unwrap();
    let series = data.add_series(values, interpolation).unwrap();
    let options = SampleOptions::new().preserve_changes(series);
    data.sample(&options).unwrap().indices
}

fn rows_above(upper: Input, lower: Input) -> Vec<usize> {
    let x = x(upper.0.len());
    let mut data = Dataset::new(&x).unwrap();
    let upper = data.add_series(upper.0, upper.1).unwrap();
    let lower = data.add_series(lower.0, lower.1).unwrap();
    let options = SampleOptions::new().preserve_above(upper, lower);
    data.sample(&options).unwrap().indices
}

#[test]
fn keeps_the_first_and_last_row_once() {
    assert_eq!(rows_alone((&[7.0], Linear)), [0]);
    assert_eq!(rows_alone((&[7.0, 8.0], Linear)), [0, 1]);
    assert_eq!(rows_alone((&[7.0, 8.0, 9.0, 5.0], Linear)), [0, 3]);
}

#[test]
fn keeps_step_changes_only_when_requested() {
    let gear = [4.0, 4.0, 4.0, 5.0, 5.0, 5.0, 5.0, 3.0, 3.0, 3.0];
    assert_eq!(rows_alone((&gear, StepAfter)), [0, 9]);
    assert_eq!(rows_with_changes((&gear, StepAfter)), [0, 2, 3, 6, 7, 9]);
    assert_eq!(rows_with_changes((&gear, Linear)), [0, 9]);

    let adjacent = [4.0, 4.0, 4.0, 5.0, 6.0, 6.0, 6.0, 6.0];
    assert_eq!(rows_alone((&adjacent, StepAfter)), [0, 7]);
    assert_eq!(rows_with_changes((&adjacent, StepAfter)), [0, 2, 3, 4, 7]);
}

#[test]
fn keeps_step_changes_for_above_series_but_not_unrelated_ones() {
    let x = x(6);
    let upper_values = [0.0, 1.0, 2.0, 0.0, 0.0, 0.0];
    let lower_values = [0.0; 6];
    let gear = [4.0, 4.0, 4.0, 4.0, 4.0, 5.0];

    let mut data = Dataset::new(&x).unwrap();
    let gear = data.add_series(&gear, StepAfter).unwrap();
    let upper = data.add_series(&upper_values, Linear).unwrap();
    let lower = data.add_series(&lower_values, Linear).unwrap();

    let above_only = SampleOptions::new().preserve_above(upper, lower);
    assert_eq!(data.sample(&above_only).unwrap().indices, [0, 1, 2, 3, 5]);

    let with_gear = above_only.preserve_changes(gear);
    assert_eq!(data.sample(&with_gear).unwrap().indices, [0, 1, 2, 3, 4, 5]);
}

#[test]
fn keeps_rows_picked_by_the_caller() {
    let x = x(6);
    let values = [1.0; 6];
    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&values, Linear).unwrap();

    let options = SampleOptions::new().preserve_rows(&[4, 1, 4]);
    assert_eq!(data.sample(&options).unwrap().indices, [0, 1, 4, 5]);
}

#[test]
fn keeps_crossings_and_the_peak_between_them() {
    let speed = [
        60.0, 65.0, 70.0, 90.0, 92.0, 95.0, 92.0, 90.0, 70.0, 65.0, 60.0,
    ];
    let limit = [80.0; 11];
    assert_eq!(
        rows_above((&speed, Linear), (&limit, Linear)),
        [0, 2, 3, 5, 7, 8, 10]
    );
}

#[test]
fn touching_is_not_above() {
    let speed = [60.0, 70.0, 80.0, 70.0, 60.0];
    assert_eq!(rows_above((&speed, Linear), (&[80.0; 5], Linear)), [0, 4]);
}

#[test]
fn keeps_the_earliest_of_tied_peaks() {
    let speed = [85.0, 90.0, 95.0, 95.0, 90.0, 85.0];
    assert_eq!(
        rows_above((&speed, Linear), (&[80.0; 6], Linear)),
        [0, 2, 5]
    );
}

#[test]
fn preserves_only_the_requested_direction() {
    let speed = [70.0, 60.0, 50.0, 60.0, 70.0];
    let limit = [80.0; 5];
    assert_eq!(rows_above((&limit, Linear), (&speed, Linear)), [0, 2, 4]);
    assert_eq!(rows_above((&speed, Linear), (&limit, Linear)), [0, 4]);
}

#[test]
fn keeps_each_peak_when_a_stretch_ends_between_rows() {
    let speed = [100.0, 70.0, 72.0, 75.0, 72.0, 70.0, 50.0, 40.0];
    let limit = [80.0, 60.0, 60.0, 60.0, 60.0, 60.0, 60.0, 60.0];
    assert_eq!(
        rows_above((&speed, Linear), (&limit, StepAfter)),
        [0, 1, 3, 5, 6, 7]
    );
    assert_eq!(rows_above((&speed, Linear), (&limit, Linear)), [0, 5, 6, 7]);
}

#[test]
fn a_touch_before_a_jump_ends_the_stretch() {
    let limit = [80.0, 80.0, 80.0, 60.0, 60.0, 60.0, 60.0];

    let touching = [100.0, 120.0, 100.0, 80.0, 85.0, 90.0, 85.0];
    assert_eq!(
        rows_above((&touching, Linear), (&limit, StepAfter)),
        [0, 1, 2, 3, 5, 6]
    );

    let above = [100.0, 120.0, 100.0, 81.0, 85.0, 90.0, 85.0];
    assert_eq!(
        rows_above((&above, Linear), (&limit, StepAfter)),
        [0, 1, 2, 3, 6]
    );
}

#[test]
fn counts_a_row_once_when_several_series_need_it() {
    let x = x(8);
    let gear = [4.0, 4.0, 4.0, 5.0, 5.0, 5.0, 5.0, 5.0];
    let speed = [60.0, 65.0, 70.0, 75.0, 90.0, 85.0, 82.0, 81.0];
    let limit = [80.0; 8];

    let mut data = Dataset::new(&x).unwrap();
    let gear = data.add_series(&gear, StepAfter).unwrap();
    let speed = data.add_series(&speed, Linear).unwrap();
    let limit = data.add_series(&limit, StepAfter).unwrap();

    let plain = data.sample(&SampleOptions::new()).unwrap();
    assert_eq!(plain.indices, [0, 7]);
    let with_gear = SampleOptions::new().preserve_changes(gear);
    assert_eq!(data.sample(&with_gear).unwrap().indices, [0, 2, 3, 7]);
    let both = with_gear.preserve_above(speed, limit);
    assert_eq!(data.sample(&both).unwrap().indices, [0, 2, 3, 4, 7]);
}
