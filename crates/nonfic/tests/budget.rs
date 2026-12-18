use nonfic::{
    Dataset, Error,
    Interpolation::{Linear, StepAfter},
    Overflow, SampleOptions, Selection,
};

const X: [f64; 8] = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
const PROTECTED: [usize; 5] = [0, 2, 3, 4, 7];

/// Row 3 is needed by both the gear change and the speed crossing.
fn sample(max_points: usize, overflow: Overflow) -> Result<Selection, Error> {
    let mut data = Dataset::new(&X)?;
    let gear = data.add_series(&[4.0, 4.0, 4.0, 5.0, 5.0, 5.0, 5.0, 5.0], StepAfter)?;
    let speed = data.add_series(&[60.0, 65.0, 70.0, 75.0, 90.0, 85.0, 82.0, 81.0], Linear)?;
    let limit = data.add_series(&[80.0; 8], StepAfter)?;
    data.sample(
        &SampleOptions::new()
            .preserve_changes(gear)
            .preserve_above(speed, limit)
            .max_points(max_points)
            .overflow(overflow),
    )
}

#[test]
fn a_budget_that_fits_every_protected_row_is_enough() {
    for overflow in [Overflow::Error, Overflow::Expand] {
        let exact = sample(5, overflow).unwrap();
        assert_eq!(exact.indices, PROTECTED);
        assert!(!exact.budget_exceeded);

        let spare = sample(7, overflow).unwrap();
        assert_eq!(spare.indices, [0, 2, 3, 4, 5, 6, 7]);
        assert!(!spare.budget_exceeded);
    }
}

#[test]
fn a_budget_one_short_fails_by_default() {
    assert_eq!(Overflow::default(), Overflow::Error);
    for max_points in [0, 4] {
        assert_eq!(
            sample(max_points, Overflow::default()),
            Err(Error::BudgetTooSmall {
                required: 5,
                max_points
            })
        );
    }
}

#[test]
fn expanding_keeps_every_protected_row() {
    for max_points in [0, 4] {
        let selection = sample(max_points, Overflow::Expand).unwrap();
        assert_eq!(selection.indices, PROTECTED);
        assert!(selection.budget_exceeded);
    }
}

#[test]
fn a_dataset_that_fits_is_kept_whole() {
    for max_points in [8, usize::MAX] {
        let selection = sample(max_points, Overflow::Error).unwrap();
        assert_eq!(selection.indices, [0, 1, 2, 3, 4, 5, 6, 7]);
        assert!(!selection.budget_exceeded);
    }
}

#[test]
fn a_row_picked_twice_is_counted_once() {
    let data = Dataset::new(&X).unwrap();
    for max_points in [4, 7] {
        let selection = data
            .sample(
                &SampleOptions::new()
                    .preserve_rows(&[5, 1, 5])
                    .max_points(max_points),
            )
            .unwrap();
        assert_eq!(selection.indices, [0, 1, 5, 7]);
        assert!(!selection.budget_exceeded);
    }

    let options = SampleOptions::new().preserve_rows(&[5, 1, 5]).max_points(3);
    assert_eq!(
        data.sample(&options),
        Err(Error::BudgetTooSmall {
            required: 4,
            max_points: 3
        })
    );
}

#[test]
fn a_dataset_that_fits_still_rejects_unknown_series() {
    let mut other = Dataset::new(&X).unwrap();
    let unknown = other.add_series(&X, Linear).unwrap();

    let data = Dataset::new(&X).unwrap();
    let options = SampleOptions::new()
        .preserve_above(unknown, unknown)
        .max_points(8);
    assert_eq!(data.sample(&options), Err(Error::UnknownSeries));
}
