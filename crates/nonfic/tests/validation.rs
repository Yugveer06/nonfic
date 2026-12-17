use nonfic::{Dataset, Error, Interpolation::Linear, SampleOptions};

#[test]
fn rejects_invalid_x() {
    let error = |x: &[f64]| Dataset::new(x).unwrap_err();

    assert_eq!(error(&[]), Error::EmptyInput);
    assert_eq!(
        error(&[0.0, 1.0, 1.0, 3.0]),
        Error::NonIncreasingX { row: 2 }
    );
    assert_eq!(
        error(&[0.0, 3.0, 2.0, 4.0]),
        Error::NonIncreasingX { row: 2 }
    );
    assert_eq!(error(&[f64::NAN]), Error::NonFiniteX { row: 0 });
    assert_eq!(error(&[0.0, f64::NAN, 2.0]), Error::NonFiniteX { row: 1 });
    assert_eq!(
        error(&[0.0, 1.0, f64::INFINITY]),
        Error::NonFiniteX { row: 2 }
    );
}

#[test]
fn rejects_invalid_series() {
    let mut data = Dataset::new(&[0.0, 3.0, 100.0]).unwrap();
    let mut error = |values| data.add_series(values, Linear).unwrap_err();

    for (values, actual) in [(&[][..], 0), (&[1.0; 2], 2), (&[1.0; 4], 4)] {
        assert_eq!(
            error(values),
            Error::LengthMismatch {
                expected: 3,
                actual
            }
        );
    }
    assert_eq!(
        error(&[1.0, f64::INFINITY, f64::NAN]),
        Error::InfiniteValue { row: 1 }
    );
    assert_eq!(
        error(&[1.0, 1.0, f64::NEG_INFINITY]),
        Error::InfiniteValue { row: 2 }
    );
}

#[test]
fn accepts_missing_values() {
    let mut data = Dataset::new(&[0.0, 1.0, 2.0]).unwrap();
    assert!(data.add_series(&[f64::NAN; 3], Linear).is_ok());
}

#[test]
fn rejects_a_series_the_dataset_does_not_have() {
    let mut other = Dataset::new(&[0.0]).unwrap();
    let first = other.add_series(&[1.0], Linear).unwrap();
    let second = other.add_series(&[1.0], Linear).unwrap();

    let mut data = Dataset::new(&[0.0]).unwrap();
    data.add_series(&[1.0], Linear).unwrap();
    for (upper, lower) in [(first, second), (second, first)] {
        assert_eq!(
            data.sample(&SampleOptions::new().preserve_above(upper, lower)),
            Err(Error::UnknownSeries)
        );
    }
    assert_eq!(
        data.sample(&SampleOptions::new().preserve_changes(second)),
        Err(Error::UnknownSeries)
    );
}

#[test]
fn rejects_preserved_rows_outside_the_dataset() {
    let mut data = Dataset::new(&[0.0, 1.0, 2.0]).unwrap();
    data.add_series(&[1.0; 3], Linear).unwrap();

    for row in [3, usize::MAX] {
        let options = SampleOptions::new().preserve_rows(&[0, row]);
        assert_eq!(data.sample(&options), Err(Error::RowOutOfRange { row }));
        assert_eq!(
            data.sample(&options.max_points(3)),
            Err(Error::RowOutOfRange { row })
        );
    }
}
