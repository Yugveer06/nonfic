use nonfic::{Dataset, Error, Interpolation, Overflow, Reason, SampleOptions, SeriesId};
use self_cell::self_cell;

struct Columns {
    x: Vec<f64>,
    series: Vec<Vec<f64>>,
}

self_cell!(
    struct Frame {
        owner: Columns,
        #[covariant]
        dependent: Dataset,
    }
);

/// A validated dataset that owns its columns, so repeated sampling never
/// revalidates or copies them.
pub(crate) struct Engine {
    frame: Frame,
    ids: Vec<SeriesId>,
}

/// Arguments arrive as `f64` because JavaScript numbers wrap silently when the
/// glue narrows them to integers. They are checked here instead.
#[derive(Default)]
pub(crate) struct Request<'a> {
    /// Pairs of series indices: the upper series, then the lower one.
    pub(crate) above: &'a [f64],
    pub(crate) changes: &'a [f64],
    pub(crate) extrema: &'a [f64],
    pub(crate) rows: &'a [f64],
    /// Empty for the whole dataset, otherwise `[start, end]`.
    pub(crate) range: &'a [f64],
    pub(crate) max_points: Option<f64>,
    pub(crate) expand: bool,
}

pub(crate) struct Sampled {
    pub(crate) indices: Vec<u32>,
    pub(crate) reasons: Vec<u16>,
    pub(crate) protected: u32,
    pub(crate) budget_exceeded: bool,
}

#[derive(Debug, PartialEq)]
pub(crate) enum Failure {
    Nonfic {
        error: Error,
        series: Option<usize>,
    },
    UnknownInterpolation {
        code: f64,
    },
    NotAnInteger {
        argument: &'static str,
        position: Option<usize>,
        value: f64,
    },
    BadArgument {
        argument: &'static str,
        position: Option<usize>,
        expected: &'static str,
    },
    UnknownSeries {
        index: u32,
    },
    OddPairs {
        length: usize,
    },
    BadRange {
        length: usize,
    },
}

impl Failure {
    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Nonfic { error, .. } => match error {
                Error::EmptyInput => "EmptyInput",
                Error::NonFiniteX { .. } => "NonFiniteX",
                Error::NonIncreasingX { .. } => "NonIncreasingX",
                Error::LengthMismatch { .. } => "LengthMismatch",
                Error::InfiniteValue { .. } => "InfiniteValue",
                Error::UnknownSeries => "UnknownSeries",
                Error::RowOutOfRange { .. } => "RowOutOfRange",
                Error::InvalidRange => "InvalidRange",
                Error::BudgetTooSmall { .. } => "BudgetTooSmall",
                _ => "Unknown",
            },
            Self::UnknownInterpolation { .. } => "UnknownInterpolation",
            Self::NotAnInteger { .. } => "NotAnInteger",
            Self::BadArgument { .. } => "BadArgument",
            Self::UnknownSeries { .. } => "UnknownSeries",
            Self::OddPairs { .. } => "OddPairs",
            Self::BadRange { .. } => "BadRange",
        }
    }

    pub(crate) fn message(&self) -> String {
        match self {
            Self::Nonfic { error, series } => match series {
                Some(series) => format!("series {series}: {error}"),
                None => error.to_string(),
            },
            Self::UnknownInterpolation { code } => {
                format!("interpolation {code} is not 0 (linear) or 1 (step after)")
            }
            Self::NotAnInteger {
                argument,
                position: Some(position),
                value,
            } => format!(
                "{argument}[{position}] must be a whole number from 0 to 4294967295, got {value}"
            ),
            Self::NotAnInteger {
                argument, value, ..
            } => format!("{argument} must be a whole number from 0 to 4294967295, got {value}"),
            Self::BadArgument {
                argument,
                position: Some(position),
                expected,
            } => format!("{argument}[{position}] must be {expected}"),
            Self::BadArgument {
                argument, expected, ..
            } => format!("{argument} must be {expected}"),
            Self::UnknownSeries { index } => format!("series {index} does not exist"),
            Self::OddPairs { length } => {
                format!("above takes pairs of series, but has {length} entries")
            }
            Self::BadRange { length } => {
                format!("range takes no entries or [start, end], but has {length}")
            }
        }
    }

    /// Numbers that identify what went wrong, such as the offending row.
    pub(crate) fn fields(&self) -> Vec<(&'static str, f64)> {
        match self {
            Self::Nonfic { error, series } => {
                let mut fields = Vec::new();
                match error {
                    Error::NonFiniteX { row }
                    | Error::NonIncreasingX { row }
                    | Error::InfiniteValue { row }
                    | Error::RowOutOfRange { row } => fields.push(("row", *row as f64)),
                    Error::LengthMismatch { expected, actual } => {
                        fields.push(("expected", *expected as f64));
                        fields.push(("actual", *actual as f64));
                    }
                    Error::BudgetTooSmall {
                        required,
                        max_points,
                    } => {
                        fields.push(("required", *required as f64));
                        fields.push(("maxPoints", *max_points as f64));
                    }
                    _ => {}
                }
                fields.extend(series.map(|series| ("series", series as f64)));
                fields
            }
            Self::UnknownInterpolation { code } => vec![("code", *code)],
            Self::NotAnInteger {
                position, value, ..
            } => {
                let mut fields = vec![("value", *value)];
                fields.extend(position.map(|position| ("position", position as f64)));
                fields
            }
            Self::BadArgument { position, .. } => position
                .map(|position| vec![("position", position as f64)])
                .unwrap_or_default(),
            Self::UnknownSeries { index } => vec![("series", f64::from(*index))],
            Self::OddPairs { length } | Self::BadRange { length } => {
                vec![("length", *length as f64)]
            }
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Nonfic {
            error,
            series: None,
        }
    }
}

/// 0 is linear and 1 is step after.
pub(crate) fn interpolation(code: f64) -> Result<Interpolation, Failure> {
    if code == 0.0 {
        Ok(Interpolation::Linear)
    } else if code == 1.0 {
        Ok(Interpolation::StepAfter)
    } else {
        Err(Failure::UnknownInterpolation { code })
    }
}

fn whole_number(
    value: f64,
    argument: &'static str,
    position: Option<usize>,
) -> Result<u32, Failure> {
    let fits = value >= 0.0 && value <= f64::from(u32::MAX) && f64::from(value as u32) == value;
    if fits {
        Ok(value as u32)
    } else {
        Err(Failure::NotAnInteger {
            argument,
            position,
            value,
        })
    }
}

fn whole_numbers(values: &[f64], argument: &'static str) -> Result<Vec<u32>, Failure> {
    values
        .iter()
        .enumerate()
        .map(|(position, &value)| whole_number(value, argument, Some(position)))
        .collect()
}

/// Stable bit for each reason. JavaScript callers depend on these values, so
/// they must not follow the declaration order of [`Reason`].
pub(crate) fn reason_bit(reason: Reason) -> u16 {
    match reason {
        Reason::Edge => 1 << 0,
        Reason::Boundary => 1 << 1,
        Reason::Gap => 1 << 2,
        Reason::Change => 1 << 3,
        Reason::Crossing => 1 << 4,
        Reason::Peak => 1 << 5,
        Reason::Requested => 1 << 6,
        Reason::Extremum => 1 << 7,
        Reason::Fill => 1 << 8,
        // Reasons added to nonfic later share one reserved bit until they
        // get their own.
        _ => 1 << 15,
    }
}

impl Engine {
    /// Takes ownership of the columns.
    pub(crate) fn new(
        x: Vec<f64>,
        series: Vec<(Vec<f64>, Interpolation)>,
    ) -> Result<Self, Failure> {
        let (series, interpolations): (Vec<_>, Vec<_>) = series.into_iter().unzip();
        let mut ids = Vec::with_capacity(series.len());
        let frame = Frame::try_new(Columns { x, series }, |columns| {
            let mut dataset = Dataset::new(&columns.x)?;
            for (index, values) in columns.series.iter().enumerate() {
                let id = dataset
                    .add_series(values, interpolations[index])
                    .map_err(|error| Failure::Nonfic {
                        error,
                        series: Some(index),
                    })?;
                ids.push(id);
            }
            Ok::<_, Failure>(dataset)
        })?;
        Ok(Self { frame, ids })
    }

    pub(crate) fn rows(&self) -> usize {
        self.frame.borrow_owner().x.len()
    }

    pub(crate) fn series_count(&self) -> usize {
        self.ids.len()
    }

    pub(crate) fn sample(&self, request: &Request) -> Result<Sampled, Failure> {
        if !request.above.len().is_multiple_of(2) {
            return Err(Failure::OddPairs {
                length: request.above.len(),
            });
        }
        let above = whole_numbers(request.above, "above")?;
        let changes = whole_numbers(request.changes, "changes")?;
        let extrema = whole_numbers(request.extrema, "extrema")?;
        let rows = whole_numbers(request.rows, "rows")?;
        let max_points = request
            .max_points
            .map(|value| whole_number(value, "maxPoints", None))
            .transpose()?;

        let mut options = SampleOptions::new();
        let (pairs, _) = above.as_chunks::<2>();
        for [upper, lower] in pairs {
            options = options.preserve_above(self.id(*upper)?, self.id(*lower)?);
        }
        for &index in &changes {
            options = options.preserve_changes(self.id(index)?);
        }
        for &index in &extrema {
            options = options.preserve_extrema(self.id(index)?);
        }
        if !rows.is_empty() {
            let rows: Vec<usize> = rows.iter().map(|&row| row as usize).collect();
            options = options.preserve_rows(&rows);
        }
        match *request.range {
            [] => {}
            [start, end] => options = options.x_range(start, end),
            _ => {
                return Err(Failure::BadRange {
                    length: request.range.len(),
                });
            }
        }
        if let Some(max_points) = max_points {
            options = options.max_points(max_points as usize);
        }
        if request.expand {
            options = options.overflow(Overflow::Expand);
        }

        let selection = self.frame.borrow_dependent().sample(&options)?;
        let reasons = selection
            .reasons
            .iter()
            .map(|reasons| {
                reasons
                    .iter()
                    .fold(0, |bits, reason| bits | reason_bit(reason))
            })
            .collect();
        Ok(Sampled {
            indices: selection.indices.iter().map(|&row| row as u32).collect(),
            reasons,
            protected: selection.protected as u32,
            budget_exceeded: selection.budget_exceeded,
        })
    }

    fn id(&self, index: u32) -> Result<SeriesId, Failure> {
        self.ids
            .get(index as usize)
            .copied()
            .ok_or(Failure::UnknownSeries { index })
    }
}
