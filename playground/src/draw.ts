import type { ChartError } from "./audit.ts";
import type { Scenario } from "./datasets.ts";
import type { Reduction, Shared } from "./scene.ts";
import type { Palette } from "./theme.ts";

export type View = "lines" | "gap" | "ring" | "tape" | "harp";

export interface Picture {
  scenario: Scenario;
  /** The lowest and highest value of both lines, before any pull. */
  range: readonly [number, number];
  /** How far the first line gets below and above the second, before any pull. */
  reach: readonly [below: number, above: number];
  alone: Reduction;
  together: Shared | { required: number };
  view: View;
  showData: boolean;
}

export interface Size {
  width: number;
  height: number;
}

type Context = CanvasRenderingContext2D;
type Project = (across: number, value: number) => readonly [number, number];

/**
 * What a chart draws between neighboring rows: segment `i` runs from row `i` to row `i + 1`.
 * Both ends are NaN where nothing is drawn. A step jumps between one segment's end and the next start.
 */
interface Trace {
  starts: Float64Array;
  ends: Float64Array;
}

const TOP = 40;
const BOTTOM = 34;
const LEFT = 48;
const RIGHT = 16;
const RING_OPENING = 0.06;
const FONT = '11px "Roboto Mono Variable", monospace';

function traceOf(values: Float64Array, interpolation: "linear" | "stepAfter"): Trace {
  const starts = values.slice(0, -1);
  const ends = values.slice(1);
  for (let segment = 0; segment < starts.length; segment++) {
    if (Number.isNaN(starts[segment]) || Number.isNaN(ends[segment])) {
      starts[segment] = Number.NaN;
      ends[segment] = Number.NaN;
    } else if (interpolation === "stepAfter") {
      ends[segment] = starts[segment];
    }
  }
  return { starts, ends };
}

function difference(upper: Trace, lower: Trace): Trace {
  return {
    starts: upper.starts.map((value, segment) => value - lower.starts[segment]),
    ends: upper.ends.map((value, segment) => value - lower.ends[segment]),
  };
}

function level(value: number, segments: number): Trace {
  const flat = new Float64Array(segments).fill(value);
  return { starts: flat, ends: flat };
}

interface Traces {
  first: Trace;
  second: Trace;
  gap: Trace;
}

function tracesOf(scenario: Scenario, first: Float64Array, second: Float64Array): Traces {
  const firstTrace = traceOf(first, scenario.first.interpolation);
  const secondTrace = traceOf(second, scenario.second.interpolation);
  return { first: firstTrace, second: secondTrace, gap: difference(firstTrace, secondTrace) };
}

interface Method {
  reduction: Reduction;
  traces: Traces;
}

interface Plot {
  context: Context;
  size: Size;
  across: Float64Array;
  palette: Palette;
  /** How many pieces each segment is drawn in, so a ring stays round. */
  pieces: number;
}

function isDrawn(trace: Trace, segment: number): boolean {
  return !Number.isNaN(trace.starts[segment]);
}

function strokeTrace(plot: Plot, trace: Trace, project: Project, only?: (segment: number) => boolean): void {
  const { context, across, pieces } = plot;
  context.beginPath();
  let connected = false;
  for (let segment = 0; segment < trace.starts.length; segment++) {
    if (!isDrawn(trace, segment) || (only !== undefined && !only(segment))) {
      connected = false;
      continue;
    }
    const start = trace.starts[segment];
    const rise = trace.ends[segment] - start;
    const left = across[segment];
    const width = across[segment + 1] - left;
    for (let piece = 0; piece <= pieces; piece++) {
      const [x, y] = project(left + (width * piece) / pieces, start + (rise * piece) / pieces);
      if (connected) {
        context.lineTo(x, y);
      } else {
        context.moveTo(x, y);
        connected = true;
      }
    }
  }
  context.stroke();
}

/** Fills everything between two traces, whichever is higher. */
function fillBetween(plot: Plot, one: Trace, other: Trace, project: Project): void {
  const { context, across, pieces } = plot;
  const segments = one.starts.length;
  const lineTo = (trace: Trace, segment: number, at: number) => {
    const value = trace.starts[segment] + (trace.ends[segment] - trace.starts[segment]) * at;
    context.lineTo(...project(across[segment] + (across[segment + 1] - across[segment]) * at, value));
  };
  context.beginPath();
  for (let from = 0; from < segments; from++) {
    let to = from;
    while (to < segments && isDrawn(one, to) && isDrawn(other, to)) {
      to++;
    }
    if (to === from) {
      continue;
    }
    context.moveTo(...project(across[from], one.starts[from]));
    for (let segment = from; segment < to; segment++) {
      for (let piece = 0; piece <= pieces; piece++) {
        lineTo(one, segment, piece / pieces);
      }
    }
    for (let segment = to - 1; segment >= from; segment--) {
      for (let piece = pieces; piece >= 0; piece--) {
        lineTo(other, segment, piece / pieces);
      }
    }
    context.closePath();
    from = to;
  }
  context.fill();
}

/** Fills where `upper` is the higher one, over segments `[from, to)`. */
function fillAbove(plot: Plot, upper: Trace, lower: Trace, project: Project, from: number, to: number): void {
  const { context, across, pieces } = plot;
  context.beginPath();
  for (let segment = Math.max(0, from); segment < Math.min(to, upper.starts.length); segment++) {
    const gapAtStart = upper.starts[segment] - lower.starts[segment];
    const gapAtEnd = upper.ends[segment] - lower.ends[segment];
    if (!(gapAtStart > 0 || gapAtEnd > 0)) {
      continue;
    }
    const meeting = gapAtStart / (gapAtStart - gapAtEnd);
    const begin = gapAtStart < 0 ? meeting : 0;
    const end = gapAtEnd < 0 ? meeting : 1;
    const corner = (trace: Trace, at: number) =>
      project(
        across[segment] + (across[segment + 1] - across[segment]) * at,
        trace.starts[segment] + (trace.ends[segment] - trace.starts[segment]) * at,
      );
    context.moveTo(...corner(upper, begin));
    for (let piece = 1; piece <= pieces; piece++) {
      context.lineTo(...corner(upper, begin + ((end - begin) * piece) / pieces));
    }
    for (let piece = pieces; piece >= 0; piece--) {
      context.lineTo(...corner(lower, begin + ((end - begin) * piece) / pieces));
    }
    context.closePath();
  }
  context.fill();
}

function fractions(x: Float64Array): Float64Array {
  const start = x[0];
  const length = x[x.length - 1] - start;
  return x.map((value) => (value - start) / length);
}

function cartesian({ width, height }: Size, low: number, high: number, top = TOP, bottom = height - BOTTOM): Project {
  return (across, value) => [
    LEFT + across * (width - LEFT - RIGHT),
    bottom - ((value - low) / (high - low)) * (bottom - top),
  ];
}

function ringShape({ width, height }: Size) {
  return { centerX: width / 2, centerY: height / 2 + 8, outer: Math.max(40, Math.min(width, height) / 2 - 36) };
}

function ringProject(size: Size, [below, above]: Picture["reach"]): Project {
  const { centerX, centerY, outer } = ringShape(size);
  const inner = outer * 0.16;
  const scale = (outer - inner) / (below + above);
  return (across, value) => {
    const angle = -Math.PI / 2 + (RING_OPENING / 2 + across * (1 - RING_OPENING)) * 2 * Math.PI;
    const distance = inner + Math.max(0, Math.min(below + above, value + below)) * scale;
    return [centerX + Math.cos(angle) * distance, centerY + Math.sin(angle) * distance];
  };
}

/** A round number near a fifth of `length`, so axis labels stay readable. */
function tickStep(length: number): number {
  const rough = length / 5;
  const power = 10 ** Math.floor(Math.log10(rough));
  return ([1, 2, 2.5, 5, 10].find((factor) => factor * power >= rough) ?? 10) * power;
}

function drawAxes(plot: Plot, scenario: Scenario, project: Project, low: number, high: number): void {
  const { context, size, palette } = plot;
  context.font = FONT;
  context.fillStyle = palette.muted;
  context.strokeStyle = palette.grid;
  context.lineWidth = 1;
  context.textBaseline = "middle";
  context.textAlign = "right";
  const step = tickStep(high - low);
  const digits = Math.max(0, -Math.floor(Math.log10(step) + 1e-9));
  for (let tick = Math.ceil(low / step); tick * step <= high; tick++) {
    const y = Math.round(project(0, tick * step)[1]) + 0.5;
    context.beginPath();
    context.moveTo(LEFT, y);
    context.lineTo(size.width - RIGHT, y);
    context.stroke();
    context.fillText((tick * step).toFixed(digits), LEFT - 8, y);
  }
  drawTimes(plot, scenario, project, low);
}

function drawTimes(
  { context, size, palette }: Plot,
  { x, tick, formatX }: Scenario,
  project: Project,
  low: number,
): void {
  const length = x[x.length - 1] - x[0];
  const tickWidth = ((size.width - LEFT - RIGHT) * tick) / length;
  const step = tick * Math.ceil(64 / tickWidth);
  context.font = FONT;
  context.fillStyle = palette.muted;
  context.textBaseline = "alphabetic";
  context.textAlign = "center";
  for (let offset = 0; offset <= length; offset += step) {
    context.fillText(formatX(x[0] + offset), project(offset / length, low)[0], size.height - 10);
  }
}

function errorColor(error: ChartError, palette: Palette): string {
  return error.lost ? palette.lost : palette.invented;
}

/** One mark per error along the bottom, so an error too brief to see still shows. */
function drawErrorMarks(plot: Plot, errors: readonly ChartError[], y: number): void {
  const { context, across, size, palette } = plot;
  const span = size.width - LEFT - RIGHT;
  for (const error of errors) {
    const left = LEFT + across[error.first] * span;
    const right = LEFT + across[error.end - 1] * span;
    const width = Math.max(3, right - left);
    context.fillStyle = errorColor(error, palette);
    context.fillRect((left + right - width) / 2, y, width, 4);
  }
}

/** Fills each misread event: what really happened, or what the chart made up. */
function fillErrors(
  plot: Plot,
  errors: readonly ChartError[],
  project: Project,
  real: readonly [Trace, Trace],
  drawn: readonly [Trace, Trace],
): void {
  for (const error of errors) {
    if (error.kind === "bridged") {
      continue;
    }
    plot.context.fillStyle = errorColor(error, plot.palette);
    const [upper, lower] = error.lost ? real : drawn;
    fillAbove(plot, upper, lower, project, error.first - 1, error.end);
  }
}

function strokeBridges(plot: Plot, real: Trace, drawn: Trace, project: Project): void {
  const { context, palette } = plot;
  context.save();
  context.strokeStyle = palette.invented;
  context.lineWidth = 2.5;
  context.setLineDash([3, 4]);
  strokeTrace(plot, drawn, project, (segment) => !isDrawn(real, segment));
  context.restore();
}

function drawDots(plot: Plot, rows: ArrayLike<number>, values: Float64Array, project: Project, color: string): void {
  const { context, size, across } = plot;
  if (rows.length > size.width / 6) {
    return;
  }
  context.fillStyle = color;
  for (let index = 0; index < rows.length; index++) {
    const row = rows[index];
    if (!Number.isNaN(values[row])) {
      const [x, y] = project(across[row], values[row]);
      context.beginPath();
      context.arc(x, y, 2.2, 0, 2 * Math.PI);
      context.fill();
    }
  }
}

function paintLines(plot: Plot, picture: Picture, real: Traces, project: Project, method: Method): void {
  const { context, palette } = plot;
  const { reduction, traces } = method;
  const { first, second } = picture.scenario;
  context.globalAlpha = 0.16;
  context.fillStyle = palette.first;
  fillBetween(plot, real.first, traces.first, project);
  context.fillStyle = palette.second;
  fillBetween(plot, real.second, traces.second, project);
  context.globalAlpha = 0.85;
  fillErrors(plot, reduction.errors, project, [real.first, real.second], [traces.first, traces.second]);
  context.globalAlpha = 1;
  context.lineWidth = 1.5;
  context.strokeStyle = palette.second;
  strokeTrace(plot, traces.second, project);
  context.strokeStyle = palette.first;
  strokeTrace(plot, traces.first, project);
  drawDots(plot, reduction.secondRows, second.values, project, palette.second);
  drawDots(plot, reduction.firstRows, first.values, project, palette.first);
  strokeBridges(plot, real.first, traces.first, project);
  strokeBridges(plot, real.second, traces.second, project);
  drawErrorMarks(plot, reduction.errors, plot.size.height - BOTTOM + 6);
}

function paintGap(plot: Plot, real: Traces, project: Project, method: Method, marks: boolean): void {
  const { context, palette } = plot;
  const { reduction, traces } = method;
  const zero = level(0, real.gap.starts.length);
  context.globalAlpha = 0.2;
  context.fillStyle = palette.first;
  fillBetween(plot, real.gap, traces.gap, project);
  context.globalAlpha = 0.9;
  fillErrors(plot, reduction.errors, project, [real.gap, zero], [traces.gap, zero]);
  context.globalAlpha = 1;
  context.lineWidth = 1.5;
  context.strokeStyle = palette.first;
  strokeTrace(plot, traces.gap, project);
  strokeBridges(plot, real.gap, traces.gap, project);
  if (marks) {
    drawErrorMarks(plot, reduction.errors, plot.size.height - BOTTOM + 6);
  }
}

interface Lanes {
  first: Project;
  second: Project;
}

function harpLanes(size: Size, { first, second }: Scenario): Lanes {
  const lane = (values: Float64Array, top: number, bottom: number) => {
    let low = Number.POSITIVE_INFINITY;
    let high = Number.NEGATIVE_INFINITY;
    for (const value of values) {
      if (!Number.isNaN(value)) {
        low = Math.min(low, value);
        high = Math.max(high, value);
      }
    }
    const pad = high === low ? 1 : 0;
    return cartesian(size, low - pad, high + pad, top, bottom);
  };
  const body = size.height - TOP - BOTTOM;
  return {
    first: lane(first.values, TOP + 6, TOP + body * 0.3),
    second: lane(second.values, TOP + body * 0.7, TOP + body - 6),
  };
}

/** A string for every kept row: tied at both ends when both lines keep it, loose when only one does. */
function paintHarp(plot: Plot, { scenario }: Picture, lanes: Lanes, { reduction, traces }: Method): void {
  const { context, palette, across, size } = plot;
  const loose = (size.height - TOP - BOTTOM) * 0.13;
  const inFirst = new Set(Array.from(reduction.firstRows));
  const inSecond = new Set(Array.from(reduction.secondRows));
  context.lineWidth = 1;
  for (const row of new Set([...inFirst, ...inSecond])) {
    const firstValue = scenario.first.values[row];
    const secondValue = scenario.second.values[row];
    const tied = inFirst.has(row) && inSecond.has(row);
    if (tied ? Number.isNaN(firstValue - secondValue) : Number.isNaN(inFirst.has(row) ? firstValue : secondValue)) {
      continue;
    }
    const [x, top] = inFirst.has(row) ? lanes.first(across[row], firstValue) : [0, 0];
    const [otherX, bottom] = inSecond.has(row) ? lanes.second(across[row], secondValue) : [0, 0];
    context.beginPath();
    context.strokeStyle = tied ? palette.tied : palette.invented;
    if (tied) {
      context.moveTo(x, top);
      context.lineTo(otherX, bottom);
    } else if (inFirst.has(row)) {
      context.moveTo(x, top);
      context.lineTo(x, top + loose);
    } else {
      context.moveTo(otherX, bottom);
      context.lineTo(otherX, bottom - loose);
    }
    context.stroke();
  }
  context.lineWidth = 1.5;
  context.strokeStyle = palette.second;
  strokeTrace(plot, traces.second, lanes.second);
  context.strokeStyle = palette.first;
  strokeTrace(plot, traces.first, lanes.first);
  drawDots(plot, reduction.secondRows, scenario.second.values, lanes.second, palette.second);
  drawDots(plot, reduction.firstRows, scenario.first.values, lanes.first, palette.first);
}

function tapeBands({ height }: Size): readonly { top: number; height: number }[] {
  const space = 30;
  const band = (height - TOP - BOTTOM - 2 * space) / 3;
  return [0, 1, 2].map((index) => ({ top: TOP + index * (band + space), height: band }));
}

/** Each row as a stripe: bright while the first line is above, and darker the closer it is below. */
function paintTape(plot: Plot, picture: Picture, real: Traces, methods: readonly (Method | undefined)[]): void {
  const { context, size, palette, across } = plot;
  const span = size.width - LEFT - RIGHT;
  const bands = tapeBands(size);
  const names = ["data", "lttb", "nonfic"];
  [real, methods[0]?.traces, methods[1]?.traces].forEach((traces, index) => {
    const { top, height } = bands[index];
    context.globalAlpha = 1;
    context.font = FONT;
    context.textAlign = "left";
    context.textBaseline = "alphabetic";
    context.fillStyle = palette.text;
    context.fillText(names[index], LEFT, top - 8);
    context.fillStyle = palette.field;
    context.fillRect(LEFT, top, span, height);
    if (traces === undefined) {
      return;
    }
    const { starts } = traces.gap;
    for (const events of [false, true]) {
      context.fillStyle = events ? palette.first : palette.second;
      for (let segment = 0; segment < starts.length; segment++) {
        const gap = starts[segment];
        if (Number.isNaN(gap) || gap > 0 !== events) {
          continue;
        }
        const left = LEFT + across[segment] * span;
        const width = (across[segment + 1] - across[segment]) * span;
        context.globalAlpha = events ? 1 : 0.1 + 0.4 * Math.max(0, 1 + gap / picture.reach[0]) ** 2;
        context.fillRect(left, top, events ? Math.max(1.5, width) : width, height);
      }
    }
    context.globalAlpha = 1;
    const errors = index === 0 ? [] : (methods[index - 1]?.reduction.errors ?? []);
    for (const error of errors) {
      if (error.kind === "bridged") {
        const left = LEFT + across[error.first] * span;
        hatch(context, left, top, (across[error.end - 1] - across[error.first]) * span, height, palette.invented);
      }
    }
    drawErrorMarks(plot, errors, top + height + 4);
  });
  const x = cartesian(size, 0, 1);
  drawTimes(plot, picture.scenario, x, 0);
}

function hatch(context: Context, left: number, top: number, width: number, height: number, color: string): void {
  context.save();
  context.beginPath();
  context.rect(left, top, width, height);
  context.clip();
  context.strokeStyle = color;
  context.lineWidth = 1.5;
  context.beginPath();
  for (let offset = -height; offset < width; offset += 7) {
    context.moveTo(left + offset, top + height);
    context.lineTo(left + offset + height, top);
  }
  context.stroke();
  context.restore();
}

function bounds({ view, range, reach }: Picture): readonly [number, number] {
  if (view === "gap") {
    return [-reach[0] * 1.06, reach[1] * 1.06];
  }
  const pad = (range[1] - range[0]) * 0.12;
  return [range[0] - pad, range[1] + pad];
}

function drawCurtain({ context, size, palette }: Plot, split: number): void {
  const x = Math.round(split * size.width) + 0.5;
  context.strokeStyle = palette.text;
  context.globalAlpha = 0.5;
  context.lineWidth = 1;
  context.beginPath();
  context.moveTo(x, 0);
  context.lineTo(x, size.height);
  context.stroke();
  context.globalAlpha = 1;
  const middle = size.height / 2;
  context.fillStyle = palette.control;
  context.beginPath();
  context.roundRect(x - 14, middle - 14, 28, 28, 4);
  context.fill();
  context.strokeStyle = palette.controlText;
  context.lineWidth = 1.5;
  context.beginPath();
  for (const direction of [-1, 1]) {
    context.moveTo(x + direction * 4, middle - 4);
    context.lineTo(x + direction * 8, middle);
    context.lineTo(x + direction * 4, middle + 4);
  }
  context.stroke();
}

function drawTitle({ context, size, palette }: Plot, name: string, right: boolean, errors?: number, needs?: number) {
  context.font = '500 13px "Roboto Mono Variable", monospace';
  context.textBaseline = "alphabetic";
  context.textAlign = right ? "right" : "left";
  const detail = needs === undefined ? (errors === 0 ? "nothing wrong" : `${errors} wrong`) : `needs ${needs} points`;
  const x = right ? size.width - RIGHT : LEFT;
  const detailWidth = context.measureText(detail).width;
  const nameWidth = context.measureText(`${name} `).width;
  context.fillStyle = palette.text;
  context.fillText(name, right ? x - detailWidth - 8 : x, 24);
  context.fillStyle = needs !== undefined ? palette.lost : errors === 0 ? palette.fine : palette.invented;
  context.fillText(detail, right ? x : x + nameWidth, 24);
}

/** Paints the whole chart. `split` is how far across the curtain is, lttb to its left and nonfic to its right. */
export function paint(context: Context, size: Size, picture: Picture, palette: Palette, split: number): void {
  const { scenario, alone, together, view, showData, reach } = picture;
  const across = fractions(scenario.x);
  const pieces = view === "ring" ? Math.ceil(240 / across.length) : 1;
  const plot: Plot = { context, size, across, palette, pieces };
  const real = tracesOf(scenario, scenario.first.values, scenario.second.values);
  const method = (reduction: Reduction): Method => ({
    reduction,
    traces: tracesOf(scenario, reduction.firstDrawn, reduction.secondDrawn),
  });
  const left = method(alone);
  const right = "errors" in together ? method(together) : undefined;

  context.clearRect(0, 0, size.width, size.height);
  context.lineJoin = "round";
  if (view === "tape") {
    paintTape(plot, picture, real, [left, right]);
    return;
  }

  const [low, high] = bounds(picture);
  const project = view === "ring" ? ringProject(size, reach) : cartesian(size, low, high);
  const lanes = view === "harp" ? harpLanes(size, scenario) : undefined;
  if (view === "ring") {
    context.strokeStyle = palette.second;
    context.lineWidth = 1;
    strokeTrace(plot, level(0, across.length - 1), project);
  } else if (view === "harp") {
    drawTimes(plot, scenario, project, low);
  } else {
    drawAxes(plot, scenario, project, low, high);
  }
  if (view === "gap") {
    context.strokeStyle = palette.second;
    context.lineWidth = 1;
    strokeTrace(plot, level(0, across.length - 1), project);
  }

  if (showData) {
    context.lineWidth = 1;
    context.strokeStyle = palette.data;
    if (view === "lines") {
      strokeTrace(plot, real.second, project);
      strokeTrace(plot, real.first, project);
    } else if (lanes !== undefined) {
      strokeTrace(plot, real.second, lanes.second);
      strokeTrace(plot, real.first, lanes.first);
    } else {
      strokeTrace(plot, real.gap, project);
    }
  }

  const edge = split * size.width;
  const side = (from: number, to: number, drawSide: () => void) => {
    context.save();
    context.beginPath();
    context.rect(from, 0, to - from, size.height);
    context.clip();
    drawSide();
    context.restore();
  };
  if (showData && (view === "gap" || view === "ring")) {
    context.globalAlpha = 0.22;
    context.fillStyle = palette.data;
    fillBetween(plot, real.gap, level(0, across.length - 1), project);
    context.globalAlpha = 1;
  }
  const paintMethod = (shown: Method) => {
    context.save();
    context.beginPath();
    context.rect(0, TOP - 6, size.width, size.height);
    context.clip();
    if (view === "lines") {
      paintLines(plot, picture, real, project, shown);
    } else if (lanes !== undefined) {
      paintHarp(plot, picture, lanes, shown);
    } else {
      paintGap(plot, real, project, shown, view === "gap");
    }
    context.restore();
  };
  side(0, edge, () => {
    paintMethod(left);
    drawTitle(plot, "lttb", false, alone.errors.length);
  });
  side(edge, size.width, () => {
    if (right !== undefined) {
      paintMethod(right);
      drawTitle(plot, "nonfic", true, right.reduction.errors.length);
    } else if ("required" in together) {
      drawTitle(plot, "nonfic", true, undefined, together.required);
    }
  });
  drawCurtain(plot, split);
}

/** The original row nearest to a point on the canvas. */
export function rowAt(size: Size, picture: Picture, pointerX: number, pointerY: number): number {
  let across = (pointerX - LEFT) / (size.width - LEFT - RIGHT);
  if (picture.view === "ring") {
    const { centerX, centerY } = ringShape(size);
    const turn = (Math.atan2(pointerY - centerY, pointerX - centerX) + Math.PI / 2) / (2 * Math.PI);
    across = ((turn < 0 ? turn + 1 : turn) - RING_OPENING / 2) / (1 - RING_OPENING);
  }
  const { x } = picture.scenario;
  const target = x[0] + Math.max(0, Math.min(1, across)) * (x[x.length - 1] - x[0]);
  let low = 0;
  let high = x.length - 1;
  while (high - low > 1) {
    const middle = (low + high) >> 1;
    if (x[middle] <= target) {
      low = middle;
    } else {
      high = middle;
    }
  }
  return target - x[low] <= x[high] - target ? low : high;
}

/** The value of the first line a pull to `pointerY` asks for, or undefined where pulling makes no sense. */
export function pulledValue(size: Size, picture: Picture, row: number, pointerY: number): number | undefined {
  if (picture.view !== "lines" && picture.view !== "gap") {
    return undefined;
  }
  const [low, high] = bounds(picture);
  const y = Math.max(TOP, Math.min(size.height - BOTTOM, pointerY));
  const value = low + ((size.height - BOTTOM - y) / (size.height - BOTTOM - TOP)) * (high - low);
  return picture.view === "gap" ? value + picture.scenario.second.values[row] : value;
}

/** Marks the hovered row on an otherwise empty overlay. Returns where the tooltip belongs. */
export function paintHover(
  context: Context,
  size: Size,
  picture: Picture,
  palette: Palette,
  row: number,
): readonly [number, number] {
  const { scenario, view, reach } = picture;
  const { x, first, second } = scenario;
  const across = (x[row] - x[0]) / (x[x.length - 1] - x[0]);
  const gap = first.values[row] - second.values[row];
  const [low, high] = bounds(picture);
  const dot = (point: readonly [number, number], color: string) => {
    context.fillStyle = color;
    context.strokeStyle = palette.background;
    context.lineWidth = 2;
    context.beginPath();
    context.arc(point[0], point[1], 4.5, 0, 2 * Math.PI);
    context.fill();
    context.stroke();
  };
  context.strokeStyle = palette.muted;
  context.lineWidth = 1;
  if (view === "ring") {
    const project = ringProject(size, reach);
    const { centerX, centerY } = ringShape(size);
    const tip = project(across, reach[1]);
    context.beginPath();
    context.moveTo(centerX, centerY);
    context.lineTo(...tip);
    context.stroke();
    if (!Number.isNaN(gap)) {
      dot(project(across, gap), palette.first);
    }
    return tip;
  }
  const project = cartesian(size, low, high);
  const hairline = Math.round(project(across, low)[0]) + 0.5;
  context.beginPath();
  context.moveTo(hairline, TOP);
  context.lineTo(hairline, size.height - BOTTOM);
  context.stroke();
  if (view === "lines" || view === "harp") {
    const lanes = view === "harp" ? harpLanes(size, scenario) : { first: project, second: project };
    for (const [lane, values, color] of [
      [lanes.second, second.values, palette.second],
      [lanes.first, first.values, palette.first],
    ] as const) {
      if (!Number.isNaN(values[row])) {
        dot(lane(across, values[row]), color);
      }
    }
  } else if (view === "gap" && !Number.isNaN(gap)) {
    dot(project(across, gap), palette.first);
  }
  return [hairline, TOP];
}
