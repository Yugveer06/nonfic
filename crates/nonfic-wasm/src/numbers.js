// Returns a Float64Array holding the entries of `array`, or the position of
// the first entry that is not a number. One loop in JavaScript replaces a
// call across the WebAssembly boundary per entry.
export function copyNumbers(array) {
  const length = array.length;
  const copy = new Float64Array(length);
  for (let position = 0; position < length; position++) {
    const entry = array[position];
    if (typeof entry !== "number") return position;
    copy[position] = entry;
  }
  return copy;
}
