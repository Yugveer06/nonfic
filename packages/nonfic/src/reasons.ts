/** Why a row is in a selection. Each value is one bit of an entry in `Selection.reasons`. */
export const Reason = {
  /** The first or last row inside the active range. */
  Edge: 1,
  /** A row outside the `range` that a segment crossing its edge ends on. */
  Boundary: 2,
  /** A row beside a run of missing values. */
  Gap: 4,
  /** A row on either side of a change in a `stepAfter` series. */
  Change: 8,
  /** A row on either side of a segment where one series passes another. */
  Crossing: 16,
  /** The row with the largest gap in a stretch where one series is above another. */
  Peak: 32,
  /** A row listed in `rows`. */
  Requested: 64,
  /** A row holding the lowest or highest value of a series in `extrema`. */
  Extremum: 128,
  /** A row chosen with spare budget. */
  Fill: 256,
  /** A reason added in a later version of nonfic that this version has no name for. */
  Other: 32768,
} as const;

export type ReasonName = keyof typeof Reason;

const NAMES = Object.keys(Reason) as ReasonName[];

/** Whether a row's `reasons` entry includes `reason`. */
export function hasReason(reasons: number, reason: number): boolean {
  return (reasons & reason) !== 0;
}

/** The names of the reasons in a row's `reasons` entry, in the order of `Reason`. */
export function reasonNames(reasons: number): ReasonName[] {
  return NAMES.filter((name) => (reasons & Reason[name]) !== 0);
}
