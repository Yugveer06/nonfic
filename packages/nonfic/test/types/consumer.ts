import {
  Dataset,
  NonficError,
  Reason,
  hasReason,
  init,
  isNonficError,
  reasonNames,
  type Selection,
} from "nonfic";

await init();

const dataset = new Dataset({
  x: new Float64Array([0, 1, 2]),
  series: [
    { values: [1, 2, 3], interpolation: "linear" },
    { values: new Float32Array([3, 2, 1]), interpolation: "stepAfter" },
  ],
});

const selection: Selection = dataset.sample({
  above: [[0, 1]],
  changes: [1],
  extrema: new Uint32Array([0]),
  range: [0, 2],
  maxPoints: 10,
  overflow: "expand",
});
const indices: Uint32Array = selection.indices;
const first: number | undefined = selection.reasons[0];
const edge: boolean = hasReason(first ?? 0, Reason.Edge);
const names: string[] = reasonNames(first ?? 0);
dataset.free();

try {
  dataset.sample();
} catch (error) {
  if (isNonficError(error)) {
    const details = error.details;
    if (details.kind === "BudgetTooSmall") {
      const needed: number = details.required;
      const limit: number = details.maxPoints;
      void [needed, limit];
    }
    const kind: string = error.kind;
    void kind;
  }
  void (error instanceof NonficError);
}

// @ts-expect-error a string is not an array of numbers
new Dataset({ x: "012", series: [] });
// @ts-expect-error interpolation is a name, not a number
new Dataset({ x: [0], series: [{ values: [1], interpolation: 1 }] });
// @ts-expect-error unknown option
dataset.sample({ maxpoints: 1 });
// @ts-expect-error overflow is "error" or "expand"
dataset.sample({ overflow: "grow" });
// @ts-expect-error a pair needs two series
dataset.sample({ above: [[0]] });

void [indices, edge, names];
