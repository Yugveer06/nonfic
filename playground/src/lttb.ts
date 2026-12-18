/**
 * Largest Triangle Three Buckets over the rows in `[first, end)` that have a value,
 * the way charts reduce one series at a time. Ties keep the earliest row.
 */
export function lttb(
  x: ArrayLike<number>,
  y: ArrayLike<number>,
  first: number,
  end: number,
  threshold: number,
): number[] {
  const rows: number[] = [];
  for (let row = first; row < end; row++) {
    if (!Number.isNaN(y[row])) {
      rows.push(row);
    }
  }
  if (threshold >= rows.length) {
    return rows;
  }
  if (threshold < 3) {
    return [rows[0], rows[rows.length - 1]].slice(0, Math.max(threshold, 0));
  }

  const kept = [rows[0]];
  const every = (rows.length - 2) / (threshold - 2);
  let previous = 0;
  for (let bucket = 0; bucket < threshold - 2; bucket++) {
    const nextStart = Math.floor((bucket + 1) * every) + 1;
    const nextEnd = Math.min(Math.floor((bucket + 2) * every) + 1, rows.length);
    let averageX = 0;
    let averageY = 0;
    for (let index = nextStart; index < nextEnd; index++) {
      averageX += x[rows[index]];
      averageY += y[rows[index]];
    }
    averageX /= nextEnd - nextStart;
    averageY /= nextEnd - nextStart;

    const previousX = x[rows[previous]];
    const previousY = y[rows[previous]];
    const start = Math.floor(bucket * every) + 1;
    const stop = Math.floor((bucket + 1) * every) + 1;
    let largest = -1;
    let chosen = start;
    for (let index = start; index < stop; index++) {
      const area = Math.abs(
        (previousX - averageX) * (y[rows[index]] - previousY) - (previousX - x[rows[index]]) * (averageY - previousY),
      );
      if (area > largest) {
        largest = area;
        chosen = index;
      }
    }
    kept.push(rows[chosen]);
    previous = chosen;
  }
  kept.push(rows[rows.length - 1]);
  return kept;
}
