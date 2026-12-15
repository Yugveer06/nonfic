use std::fmt;

/// Why a dataset or a sampling request was rejected.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The dataset has no rows.
    EmptyInput,
    /// An x value is NaN or infinite.
    NonFiniteX {
        /// The first offending row.
        row: usize,
    },
    /// An x value is not greater than the one before it.
    NonIncreasingX {
        /// The first offending row.
        row: usize,
    },
    /// A series has a different number of rows than the dataset.
    LengthMismatch {
        /// The number of rows in the dataset.
        expected: usize,
        /// The number of values in the series.
        actual: usize,
    },
    /// A series value is NaN or infinite.
    NonFiniteValue {
        /// The first offending row.
        row: usize,
    },
    /// The options name a series that this dataset does not have.
    UnknownSeries,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "the dataset has no rows"),
            Self::NonFiniteX { row } => write!(f, "x is not finite at row {row}"),
            Self::NonIncreasingX { row } => {
                write!(f, "x does not increase at row {row}")
            }
            Self::LengthMismatch { expected, actual } => {
                write!(f, "expected {expected} values in the series, got {actual}")
            }
            Self::NonFiniteValue { row } => {
                write!(f, "the series value is not finite at row {row}")
            }
            Self::UnknownSeries => write!(f, "the series does not belong to this dataset"),
        }
    }
}

impl std::error::Error for Error {}
