import { reasonNames } from "nonfic-js";
import { type MouseEvent, type PointerEvent, useEffect, useLayoutEffect, useRef, useState } from "react";
import { aboveAt } from "./audit.ts";
import type { Pull } from "./datasets.ts";
import { type Picture, paint, paintHover, pulledValue, rowAt, type Size } from "./draw.ts";
import type { Reduction } from "./scene.ts";
import type { Palette } from "./theme.ts";

export type Side = "lttb" | "split" | "nonfic";

const SPLITS: Record<Side, number> = { lttb: 1, split: 0.5, nonfic: 0 };
const CURTAIN_GRAB = 14;
const SWEEP_MS = 650;

interface Sweep {
  to: number;
  duration: number;
  wait?: number;
}

/** The first visit shows lttb whole, wipes to nonfic whole, then rests, so the curtain is seen to move. */
const INTRO: readonly Sweep[] = [{ to: 0, duration: 1500, wait: 500 }];

function prefersStillness(): boolean {
  const forced = new URLSearchParams(location.search).get("motion") === "on";
  return !forced && matchMedia("(prefers-reduced-motion: reduce)").matches;
}

function eased(progress: number): number {
  return progress < 0.5 ? 4 * progress ** 3 : 1 - (2 - 2 * progress) ** 3 / 2;
}

type Gesture = { kind: "curtain" } | { kind: "pull"; row: number; fromY: number; fromValue: number; moved: boolean };

function sizeCanvas(canvas: HTMLCanvasElement | null, { width, height }: Size): CanvasRenderingContext2D | undefined {
  const context = canvas?.getContext("2d");
  if (!canvas || !context || width === 0) {
    return undefined;
  }
  const scale = devicePixelRatio;
  const pixelWidth = Math.round(width * scale);
  const pixelHeight = Math.round(height * scale);
  if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
    canvas.width = pixelWidth;
    canvas.height = pixelHeight;
  }
  context.setTransform(scale, 0, 0, scale, 0, 0);
  return context;
}

export function Stage({
  picture,
  palette,
  side,
  onSide,
  onPull,
  onReset,
}: {
  picture: Picture;
  palette: Palette;
  /** Where the curtain rests, or undefined where the visitor left it. */
  side: Side | undefined;
  onSide: (side: Side | undefined) => void;
  /** Called with the whole pull so far. `starting` marks the first call of a new one. */
  onPull: (pull: Pull, starting: boolean) => void;
  onReset: () => void;
}) {
  const chart = useRef<HTMLCanvasElement>(null);
  const overlay = useRef<HTMLCanvasElement>(null);
  const [size, setSize] = useState<Size>({ width: 0, height: 0 });
  const [hovered, setHovered] = useState<{ row: number; x: number; y: number }>();
  const [cursor, setCursor] = useState("crosshair");
  const split = useRef(1);
  const introduced = useRef(false);
  const gesture = useRef<Gesture | undefined>(undefined);
  const frame = useRef(0);
  const repaint = useRef(() => {});

  useLayoutEffect(() => {
    const canvas = chart.current;
    if (canvas === null) {
      return;
    }
    const observer = new ResizeObserver(() => {
      setSize({ width: canvas.clientWidth, height: canvas.clientHeight });
    });
    observer.observe(canvas);
    document.fonts.ready.then(() => repaint.current());
    return () => observer.disconnect();
  }, []);

  useLayoutEffect(() => {
    repaint.current = () => {
      const context = sizeCanvas(chart.current, size);
      if (context !== undefined) {
        paint(context, size, picture, palette, split.current);
      }
    };
    repaint.current();
  }, [picture, palette, size]);

  useLayoutEffect(() => {
    const context = sizeCanvas(overlay.current, size);
    if (context === undefined) {
      return;
    }
    context.clearRect(0, 0, size.width, size.height);
    if (hovered !== undefined && hovered.row < picture.scenario.x.length) {
      paintHover(context, size, picture, palette, hovered.row);
    }
  }, [hovered, picture, palette, size]);

  useEffect(() => {
    if (side === undefined) {
      return;
    }
    const rest = SPLITS[side];
    if (prefersStillness()) {
      split.current = rest;
      repaint.current();
      return;
    }
    const sweeps: Sweep[] = introduced.current
      ? [{ to: rest, duration: SWEEP_MS }]
      : [...INTRO, { to: rest, duration: 1100 }];
    let from = split.current;
    let started: number | undefined;
    let next = requestAnimationFrame(function sweep(now) {
      introduced.current = true;
      started ??= now;
      const { to, duration, wait = 0 } = sweeps[0];
      const progress = Math.max(0, Math.min(1, (now - started - wait) / duration));
      split.current = from + (to - from) * eased(progress);
      repaint.current();
      if (progress === 1) {
        if (sweeps.length === 1) {
          return;
        }
        sweeps.shift();
        from = to;
        started = now;
      }
      next = requestAnimationFrame(sweep);
    });
    return () => cancelAnimationFrame(next);
  }, [side]);

  const pointAt = (event: MouseEvent) => {
    const box = event.currentTarget.getBoundingClientRect();
    return { x: event.clientX - box.left, y: event.clientY - box.top };
  };
  const onCurtain = (x: number) => picture.view !== "tape" && Math.abs(x - split.current * size.width) < CURTAIN_GRAB;

  const down = (event: PointerEvent) => {
    const { x, y } = pointAt(event);
    if (event.button !== 0) {
      return;
    }
    if (onCurtain(x)) {
      gesture.current = { kind: "curtain" };
      onSide(undefined);
    } else {
      const row = rowAt(size, picture, x, y);
      const fromValue = picture.scenario.first.values[row];
      if (Number.isNaN(fromValue) || pulledValue(size, picture, row, y) === undefined) {
        return;
      }
      gesture.current = { kind: "pull", row, fromY: y, fromValue, moved: false };
    }
    event.currentTarget.setPointerCapture(event.pointerId);
  };

  const move = (event: PointerEvent) => {
    const { x, y } = pointAt(event);
    const active = gesture.current;
    if (active?.kind === "curtain") {
      split.current = Math.max(0, Math.min(1, x / size.width));
      onSide(undefined);
      setHovered(undefined);
      cancelAnimationFrame(frame.current);
      frame.current = requestAnimationFrame(() => repaint.current());
      return;
    }
    if (active?.kind === "pull") {
      if (!active.moved && Math.abs(y - active.fromY) < 4) {
        return;
      }
      const value = pulledValue(size, picture, active.row, y);
      if (value !== undefined && !Number.isNaN(value)) {
        onPull({ row: active.row, delta: value - active.fromValue }, !active.moved);
        active.moved = true;
      }
      setHovered({ row: active.row, x, y });
      return;
    }
    const grabbable = onCurtain(x);
    const pullable = picture.view === "lines" || picture.view === "gap";
    setCursor(grabbable ? "ew-resize" : pullable ? "ns-resize" : "crosshair");
    setHovered(grabbable ? undefined : { row: rowAt(size, picture, x, y), x, y });
  };

  const release = () => {
    gesture.current = undefined;
  };

  return (
    <div className="relative min-h-0 flex-1 overflow-hidden">
      <canvas
        ref={chart}
        className="absolute inset-0 size-full touch-none"
        style={{ cursor }}
        onPointerDown={down}
        onPointerMove={move}
        onPointerUp={release}
        onPointerCancel={release}
        onPointerLeave={() => setHovered(undefined)}
        onDoubleClick={(event) => (onCurtain(pointAt(event).x) ? onSide("split") : onReset())}
      />
      <canvas ref={overlay} className="pointer-events-none absolute inset-0 size-full" />
      {hovered !== undefined && hovered.row < picture.scenario.x.length && (
        <Tooltip picture={picture} size={size} {...hovered} />
      )}
    </div>
  );
}

function Tooltip({ picture, size, row, x, y }: { picture: Picture; size: Size; row: number; x: number; y: number }) {
  const { scenario, alone, together } = picture;
  const { first, second, event, unit, digits } = scenario;
  const shared = "errors" in together ? together : undefined;
  const number = (value: number | undefined) =>
    value === undefined || Number.isNaN(value) ? "–" : value.toFixed(digits);
  const happens = (upper: Float64Array, lower: Float64Array) =>
    Number.isNaN(upper[row] - lower[row]) ? "–" : aboveAt(upper, lower, row) ? "yes" : "no";
  const drawn = (reduction: Reduction | undefined) => {
    if (reduction === undefined) {
      return <td>–</td>;
    }
    const error = reduction.errors.find(({ first, end }) => first <= row && row < end);
    if (error === undefined) {
      return <td>{happens(reduction.firstDrawn, reduction.secondDrawn)}</td>;
    }
    return <td className={error.lost ? "text-lost" : "text-invented"}>{error.kind}</td>;
  };
  const keptAt = shared?.indices.indexOf(row) ?? -1;

  return (
    <div
      role="tooltip"
      className="pointer-events-none absolute z-10 w-68 rounded-lg bg-popover/95 p-2.5 text-popover-foreground shadow-lg"
      style={{
        left: x > size.width - 300 ? Math.max(4, x - 288) : x + 16,
        top: Math.max(4, Math.min(size.height - 120, y - 60)),
      }}
    >
      <table className="w-full text-right tabular-nums">
        <thead className="text-muted-foreground">
          <tr>
            <th className="text-left font-medium text-foreground">{scenario.formatX(scenario.x[row])}</th>
            <th className="font-normal">data</th>
            <th className="font-normal">lttb</th>
            <th className="font-normal">nonfic</th>
          </tr>
        </thead>
        <tbody>
          {[
            { series: first, usual: alone.firstDrawn, kept: shared?.firstDrawn },
            { series: second, usual: alone.secondDrawn, kept: shared?.secondDrawn },
          ].map(({ series, usual, kept }) => (
            <tr key={series.name}>
              <th className="text-left font-normal text-muted-foreground">{series.name}</th>
              <td>{number(series.values[row])}</td>
              <td>{number(usual[row])}</td>
              <td>{number(kept?.[row])}</td>
            </tr>
          ))}
          <tr>
            <th className="text-left font-normal text-muted-foreground">{event}</th>
            <td>{happens(first.values, second.values)}</td>
            {drawn(alone)}
            {drawn(shared)}
          </tr>
        </tbody>
      </table>
      <div className="mt-1.5 flex justify-between gap-2 text-muted-foreground">
        <span>
          {shared !== undefined && keptAt >= 0
            ? `kept for ${reasonNames(shared.reasons[keptAt]).join(", ").toLowerCase()}`
            : `row ${row}`}
        </span>
        <span>{unit}</span>
      </div>
    </div>
  );
}
