export type Interpolation = "linear" | "stepAfter";

/**
 * `missed`: the event happened and the chart never draws it. `invented`: the chart draws an event
 * that never happened. `shifted`: it is drawn, but starts, ends or pauses in the wrong place.
 * `bridged`: a line is drawn across missing data.
 */
export type ErrorKind = "missed" | "invented" | "shifted" | "bridged";

export const ERROR_KINDS: readonly ErrorKind[] = ["missed", "invented", "shifted", "bridged"];

/** A run of original rows `[first, end)` where the reduced chart disagrees with the data. */
export interface ChartError {
  kind: ErrorKind;
  first: number;
  end: number;
  /** Whether the chart leaves out something real, rather than drawing something that is not. */
  lost: boolean;
}

/** The value each row's x would show on a chart of only `rows`, or NaN where nothing is drawn. */
export function drawnValues(
  x: ArrayLike<number>,
  values: ArrayLike<number>,
  interpolation: Interpolation,
  rows: ArrayLike<number>,
): Float64Array {
  const drawn = new Float64Array(x.length).fill(Number.NaN);
  for (let knot = 0; knot < rows.length; knot++) {
    const left = rows[knot];
    drawn[left] = values[left];
    if (knot + 1 >= rows.length) {
      break;
    }
    const right = rows[knot + 1];
    if (Number.isNaN(values[left]) || Number.isNaN(values[right])) {
      continue;
    }
    const slope = interpolation === "stepAfter" ? 0 : (values[right] - values[left]) / (x[right] - x[left]);
    for (let row = left + 1; row < right; row++) {
      drawn[row] = values[left] + slope * (x[row] - x[left]);
    }
  }
  return drawn;
}

/** Whether `upper` is above `lower` at each row. A missing value is never above. */
export function aboveAt(upper: ArrayLike<number>, lower: ArrayLike<number>, row: number): boolean {
  return upper[row] > lower[row];
}

/** Where a chart misreports `upper` above `lower`, judged at every original row that has both values. */
export function misreadEvents(
  upper: ArrayLike<number>,
  lower: ArrayLike<number>,
  drawnUpper: ArrayLike<number>,
  drawnLower: ArrayLike<number>,
): ChartError[] {
  const errors: ChartError[] = [];
  const rows = upper.length;
  const happened = (row: number) => row >= 0 && row < rows && aboveAt(upper, lower, row);
  const wrong = (row: number) =>
    !Number.isNaN(upper[row] - lower[row]) && happened(row) !== aboveAt(drawnUpper, drawnLower, row);

  for (let row = 0; row < rows; row++) {
    if (!wrong(row)) {
      continue;
    }
    const first = row;
    const lost = happened(first);
    while (row + 1 < rows && wrong(row + 1) && happened(row + 1) === lost) {
      row++;
    }
    const end = row + 1;
    const touchesEvent = happened(first - 1) || happened(end);
    errors.push({ kind: touchesEvent ? "shifted" : lost ? "missed" : "invented", first, end, lost });
  }
  return errors;
}

/** Runs of missing values that the reduced chart draws a line across anyway. */
export function bridgedGaps(values: ArrayLike<number>, drawn: ArrayLike<number>): ChartError[] {
  const errors: ChartError[] = [];
  for (let row = 0; row < values.length; row++) {
    if (!Number.isNaN(values[row])) {
      continue;
    }
    const first = row;
    let bridged = false;
    for (; row < values.length && Number.isNaN(values[row]); row++) {
      bridged ||= !Number.isNaN(drawn[row]);
    }
    if (bridged) {
      errors.push({ kind: "bridged", first, end: row, lost: false });
    }
  }
  return errors;
}
