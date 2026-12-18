use std::fmt;

use crate::dataset::Window;

/// Why a row is in a [`Selection`](crate::Selection).
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    /// The first or last row inside the active range.
    Edge,
    /// A row outside the [`x_range`](crate::SampleOptions::x_range) that a
    /// segment crossing its edge ends on.
    Boundary,
    /// The last row before a run of missing values, its first row or the first
    /// row after it.
    ///
    /// Runs are found after clipping to the active rows, including
    /// [`Boundary`](Self::Boundary) rows. A run that began before an
    /// [`x_range`](crate::SampleOptions::x_range) starts at its boundary row.
    Gap,
    /// A row on either side of a change in a
    /// [`StepAfter`](crate::Interpolation::StepAfter) series that is protected.
    ///
    /// With an [`x_range`](crate::SampleOptions::x_range), a change counts when
    /// its jump is drawn inside the range. A jump into the first row inside the
    /// range marks that row and the [`Boundary`](Self::Boundary) row before it.
    /// A jump past the right edge is not drawn and marks nothing.
    Change,
    /// A row on either side of a segment where one series moves from above
    /// another to not above it, or the reverse.
    ///
    /// With an [`x_range`](crate::SampleOptions::x_range), only segments
    /// between two rows inside the range count. A [`Boundary`](Self::Boundary)
    /// row is kept to draw the edge segment whether or not it crosses.
    Crossing,
    /// The row with the largest gap in a stretch where one series is above
    /// another.
    Peak,
    /// A row passed to [`preserve_rows`](crate::SampleOptions::preserve_rows).
    Requested,
    /// A row holding the lowest or highest value of a series passed to
    /// [`preserve_extrema`](crate::SampleOptions::preserve_extrema).
    Extremum,
    /// A row chosen with spare budget. Rows that are kept for any other reason
    /// never have this one, even when they hold a bucket's minimum or maximum.
    Fill,
}

impl Reason {
    const ALL: [Self; 9] = [
        Self::Edge,
        Self::Boundary,
        Self::Gap,
        Self::Change,
        Self::Crossing,
        Self::Peak,
        Self::Requested,
        Self::Extremum,
        Self::Fill,
    ];

    fn bit(self) -> u16 {
        1 << self as u16
    }
}

/// Every [`Reason`] one row is kept for.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Reasons(u16);

impl Reasons {
    /// Whether the row is kept for `reason`.
    pub fn contains(self, reason: Reason) -> bool {
        self.0 & reason.bit() != 0
    }

    /// Whether the row has no reason, which no selected row does.
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Lists the reasons in the order [`Reason`] declares them.
    pub fn iter(self) -> impl Iterator<Item = Reason> {
        Reason::ALL
            .into_iter()
            .filter(move |&reason| self.contains(reason))
    }

    pub(crate) fn of(reason: Reason) -> Self {
        Self(reason.bit())
    }
}

impl fmt::Debug for Reasons {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.iter()).finish()
    }
}

pub(crate) struct Marks {
    first_in: usize,
    pub(crate) entries: Vec<(usize, Reasons)>,
}

impl Marks {
    pub(crate) fn new(window: Window) -> Self {
        Self {
            first_in: window.first_in,
            entries: Vec::new(),
        }
    }

    pub(crate) fn mark(&mut self, row: usize, reason: Reason) {
        self.entries.push((row, Reasons::of(reason)));
    }

    pub(crate) fn mark_inside(&mut self, rows: impl IntoIterator<Item = usize>, reason: Reason) {
        for row in rows {
            self.mark(row + self.first_in, reason);
        }
    }
}

pub(crate) fn merge(entries: &mut Vec<(usize, Reasons)>) {
    entries.sort_unstable_by_key(|&(row, _)| row);
    entries.dedup_by(|later, earlier| {
        let same_row = later.0 == earlier.0;
        if same_row {
            earlier.1.0 |= later.1.0;
        }
        same_row
    });
}

pub(crate) fn annotate(
    rows: impl Iterator<Item = usize>,
    protected: &[(usize, Reasons)],
) -> (Vec<usize>, Vec<Reasons>) {
    let mut protected = protected.iter().peekable();
    rows.map(|row| {
        let reasons = match protected.next_if(|&&(kept, _)| kept == row) {
            Some(&(_, reasons)) => reasons,
            None => Reasons::of(Reason::Fill),
        };
        (row, reasons)
    })
    .unzip()
}
