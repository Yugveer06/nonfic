use nonfic::{Dataset, Error, Interpolation::Linear, Overflow, SampleOptions};

const NAN: f64 = f64::NAN;

fn seconds(rows: usize) -> Vec<f64> {
    (0..rows).map(|row| row as f64).collect()
}

#[test]
fn keeps_extrema_the_fill_cannot_afford_and_checks_both_sides_of_the_budget() {
    let x = seconds(10);
    let first = [5.0, 5.0, 0.0, 5.0, 5.0, 5.0, 5.0, 9.0, 5.0, 5.0];
    let second = [5.0, 5.0, 5.0, 5.0, 8.0, 2.0, 5.0, 5.0, 5.0, 5.0];
    let mut data = Dataset::new(&x).unwrap();
    let first = data.add_series(&first, Linear).unwrap();
    let second = data.add_series(&second, Linear).unwrap();

    let fill_only = SampleOptions::new().max_points(4);
    assert_eq!(data.sample(&fill_only).unwrap().indices, [0, 2, 7, 9]);

    let second_extrema = fill_only.clone().preserve_extrema(second);
    assert_eq!(data.sample(&second_extrema).unwrap().indices, [0, 4, 5, 9]);

    let both = SampleOptions::new()
        .preserve_extrema(first)
        .preserve_extrema(second);
    assert_eq!(
        data.sample(&both.clone().max_points(5)),
        Err(Error::BudgetTooSmall {
            required: 6,
            max_points: 5
        })
    );
    assert_eq!(
        data.sample(&both.clone().max_points(6)).unwrap().indices,
        [0, 2, 4, 5, 7, 9]
    );
    let expanded = data.sample(&both.max_points(5).overflow(Overflow::Expand));
    let expanded = expanded.unwrap();
    assert_eq!(expanded.indices, [0, 2, 4, 5, 7, 9]);
    assert!(expanded.budget_exceeded);
}

#[test]
fn a_kept_row_holding_the_extreme_value_counts_and_otherwise_the_earliest_row_wins() {
    let x = seconds(5);
    let mut data = Dataset::new(&x).unwrap();
    let series = data.add_series(&[1.0, 3.0, 3.0, 3.0, 1.0], Linear).unwrap();

    let earliest = SampleOptions::new().preserve_extrema(series);
    assert_eq!(data.sample(&earliest).unwrap().indices, [0, 1, 4]);

    let kept = earliest.preserve_rows(&[3]);
    assert_eq!(data.sample(&kept).unwrap().indices, [0, 3, 4]);
}

#[test]
fn a_constant_series_keeps_one_row() {
    let x = seconds(5);
    let mut data = Dataset::new(&x).unwrap();
    let series = data.add_series(&[2.0; 5], Linear).unwrap();

    let options = SampleOptions::new().preserve_extrema(series);
    assert_eq!(data.sample(&options).unwrap().indices, [0, 4]);
}

#[test]
fn ignores_missing_values() {
    let x = seconds(6);
    let mut data = Dataset::new(&x).unwrap();
    let series = data
        .add_series(&[4.0, NAN, 9.0, 2.0, 7.0, 5.0], Linear)
        .unwrap();
    let missing = data.add_series(&[NAN; 6], Linear).unwrap();

    assert_eq!(
        data.sample(&SampleOptions::new()).unwrap().indices,
        [0, 1, 2, 5]
    );
    let options = SampleOptions::new().preserve_extrema(series);
    assert_eq!(data.sample(&options).unwrap().indices, [0, 1, 2, 3, 5]);

    let options = SampleOptions::new().preserve_extrema(missing);
    assert_eq!(
        data.sample(&options).unwrap().indices,
        data.sample(&SampleOptions::new()).unwrap().indices
    );
}

#[test]
fn considers_only_rows_inside_the_x_range() {
    let x = seconds(10);
    let values = [0.0, 3.0, 8.0, 4.0, 6.0, 1.0, 9.0, 2.0, 100.0, 7.0];
    let mut data = Dataset::new(&x).unwrap();
    let series = data.add_series(&values, Linear).unwrap();

    let on_rows = SampleOptions::new()
        .x_range(2.0, 7.0)
        .preserve_extrema(series);
    assert_eq!(data.sample(&on_rows).unwrap().indices, [2, 5, 6, 7]);

    let between_rows = SampleOptions::new()
        .x_range(2.5, 7.5)
        .max_points(5)
        .overflow(Overflow::Expand)
        .preserve_extrema(series);
    let selection = data.sample(&between_rows).unwrap();
    assert_eq!(selection.indices, [2, 3, 5, 6, 7, 8]);
    assert!(selection.budget_exceeded);
}

#[test]
fn rejects_a_series_from_another_dataset() {
    let x = seconds(3);
    let mut other = Dataset::new(&x).unwrap();
    other.add_series(&[1.0; 3], Linear).unwrap();
    let foreign = other.add_series(&[2.0; 3], Linear).unwrap();

    let mut data = Dataset::new(&x).unwrap();
    data.add_series(&[1.0; 3], Linear).unwrap();
    assert_eq!(
        data.sample(&SampleOptions::new().preserve_extrema(foreign)),
        Err(Error::UnknownSeries)
    );
}
