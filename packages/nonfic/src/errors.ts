/** What went wrong, with the numbers that identify it. */
export type NonficErrorDetails =
  | { kind: "EmptyInput" }
  | { kind: "NonFiniteX"; row: number }
  | { kind: "NonIncreasingX"; row: number }
  | { kind: "LengthMismatch"; expected: number; actual: number; series: number }
  | { kind: "InfiniteValue"; row: number; series: number }
  | { kind: "UnknownSeries"; series?: number }
  | { kind: "RowOutOfRange"; row: number }
  | { kind: "InvalidRange" }
  | { kind: "BudgetTooSmall"; required: number; maxPoints: number }
  | { kind: "UnknownInterpolation"; code?: number; value?: string }
  | { kind: "NotAnInteger"; value: number; position?: number }
  | { kind: "BadArgument"; position?: number }
  | { kind: "OddPairs"; length: number }
  | { kind: "BadRange"; length: number }
  | { kind: "UnknownOption"; option: string; value?: string }
  | { kind: "NotInitialized" }
  | { kind: "Freed" }
  | { kind: "Unknown" };

export type NonficErrorKind = NonficErrorDetails["kind"];

/** Thrown for every input the library rejects. Narrow on `details.kind`. */
export class NonficError extends Error {
  readonly details: NonficErrorDetails;

  constructor(message: string, details: NonficErrorDetails) {
    super(message);
    this.name = "NonficError";
    this.details = details;
  }

  get kind(): NonficErrorKind {
    return this.details.kind;
  }
}

/** Whether `error` is a `NonficError`, also when it comes from another copy of the package. */
export function isNonficError(error: unknown): error is NonficError {
  return (
    error instanceof Error &&
    error.name === "NonficError" &&
    typeof (error as { details?: { kind?: unknown } }).details?.kind === "string"
  );
}

/** Rebuilds the error the WebAssembly side throws, which carries its fields as properties. */
export function fromWasm(thrown: unknown): unknown {
  if (!(thrown instanceof Error) || thrown.name !== "NonficError" || "details" in thrown) {
    return thrown;
  }
  const {
    kind,
    name: _name,
    message: _message,
    stack: _stack,
    ...fields
  } = thrown as Error & {
    kind?: string;
    [field: string]: unknown;
  };
  const details = { kind: kind ?? "Unknown", ...fields } as NonficErrorDetails;
  const error = new NonficError(thrown.message, details);
  if (thrown.stack !== undefined) {
    error.stack = thrown.stack;
  }
  return error;
}
