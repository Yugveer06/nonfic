import { type Dataset, isNonficError } from "nonfic-js";
import { bridgedGaps, type ChartError, drawnValues, misreadEvents } from "./audit.ts";
import type { Scenario, Series } from "./datasets.ts";
import { lttb } from "./lttb.ts";

/** One method's reduced chart of a scenario. */
export interface Reduction {
  firstRows: ArrayLike<number>;
  secondRows: ArrayLike<number>;
  /** How many original rows either line keeps. */
  distinctRows: number;
  firstDrawn: Float64Array;
  secondDrawn: Float64Array;
  errors: ChartError[];
}

export interface Shared extends Reduction {
  indices: Uint32Array;
  reasons: Uint16Array;
  /** How many rows the rules need, leaving the rest for shape. */
  protectedRows: number;
}

export interface Rules {
  crossings: boolean;
  steps: boolean;
  extremes: boolean;
  expand: boolean;
}

function reduce(
  { x, first, second }: Scenario,
  firstRows: ArrayLike<number>,
  secondRows: ArrayLike<number>,
): Reduction {
  const firstDrawn = drawnValues(x, first.values, first.interpolation, firstRows);
  const secondDrawn = drawnValues(x, second.values, second.interpolation, secondRows);
  return {
    firstRows,
    secondRows,
    distinctRows: new Set([...Array.from(firstRows), ...Array.from(secondRows)]).size,
    firstDrawn,
    secondDrawn,
    errors: [
      ...misreadEvents(first.values, second.values, firstDrawn, secondDrawn),
      ...bridgedGaps(first.values, firstDrawn),
      ...bridgedGaps(second.values, secondDrawn),
    ],
  };
}

/** Each line reduced on its own, the usual way. */
export function reduceAlone(scenario: Scenario, budget: number): Reduction {
  const rows = ({ values }: Series) => lttb(scenario.x, values, 0, values.length, budget);
  return reduce(scenario, rows(scenario.first), rows(scenario.second));
}

/** Both lines reduced to one set of rows, or the points that would take. */
export function reduceTogether(
  scenario: Scenario,
  dataset: Dataset,
  budget: number,
  rules: Rules,
): Shared | { required: number } {
  try {
    const {
      indices,
      reasons,
      protected: protectedRows,
    } = dataset.sample({
      above: rules.crossings ? [[0, 1]] : [],
      changes: rules.steps && scenario.second.interpolation === "stepAfter" ? [1] : [],
      extrema: rules.extremes ? [0] : [],
      maxPoints: budget,
      overflow: rules.expand ? "expand" : "error",
    });
    return { ...reduce(scenario, indices, indices), indices, reasons, protectedRows };
  } catch (error) {
    if (isNonficError(error) && error.details.kind === "BudgetTooSmall") {
      return { required: error.details.required };
    }
    throw error;
  }
}
