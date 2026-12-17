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
    /// A series value is infinite. NaN marks a missing value and is accepted.
    InfiniteValue {
        /// The first offending row.
        row: usize,
    },
    /// The options name a series that this dataset does not have.
    UnknownSeries,
    /// The options name a row that this dataset does not have.
    RowOutOfRange {
        /// The offending row index.
        row: usize,
    },
    /// The requested x range is not finite or has `start > end`.
    InvalidRange,
    /// The rows that must be kept do not fit in the point budget.
    BudgetTooSmall {
        /// The smallest budget that fits them.
        required: usize,
        /// The requested budget.
        max_points: usize,
    },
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
            Self::InfiniteValue { row } => {
                write!(f, "the series value is infinite at row {row}")
            }
            Self::UnknownSeries => write!(f, "the series does not belong to this dataset"),
            Self::RowOutOfRange { row } => write!(f, "row {row} is outside the dataset"),
            Self::InvalidRange => write!(f, "the requested x range is invalid"),
            Self::BudgetTooSmall {
                required,
                max_points,
            } => {
                write!(
                    f,
                    "{required} rows must be kept, but the budget is {max_points}"
                )
            }
        }
    }
}

impl std::error::Error for Error {}
