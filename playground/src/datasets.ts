import type { DatasetInput } from "nonfic-js";
import type { Interpolation } from "./audit.ts";

export interface Series {
  name: string;
  values: Float64Array;
  interpolation: Interpolation;
}

/** Two lines and the event that matters about them: `first` above `second`. */
export interface Scenario {
  x: Float64Array;
  first: Series;
  second: Series;
  /** What it means when `first` is above `second`. */
  event: string;
  unit: string;
  digits: number;
  formatX: (x: number) => string;
  /** The distance between time labels. */
  tick: number;
  budget: { min: number; max: number; initial: number };
}

/** A vertical pull on the first line, centered on `row`. */
export interface Pull {
  row: number;
  delta: number;
}

export interface ScenarioKind {
  id: string;
  name: string;
  /** Whether noise and reseeding change it. */
  random: boolean;
  build: (seed: number, noise: number) => Scenario;
}

function seeded(seed: number): () => number {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let mixed = state;
    mixed = Math.imul(mixed ^ (mixed >>> 15), mixed | 1);
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61);
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296;
  };
}

function gaussian(random: () => number): () => number {
  return () => Math.sqrt(-2 * Math.log(1 - random())) * Math.cos(2 * Math.PI * random());
}

function bell(distance: number, width: number): number {
  return Math.exp(-((distance / width) ** 2));
}

function minutesAndSeconds(seconds: number): string {
  return `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;
}

function photoFinish(seed: number, noise: number): Scenario {
  const rows = 900;
  const random = seeded(seed);
  const normal = gaussian(random);
  const phase = random() * 6;
  const x = new Float64Array(rows);
  const chaser = new Float64Array(rows);
  const leader = new Float64Array(rows);
  let jostle = 0;
  for (let row = 0; row < rows; row++) {
    jostle = 0.9 * jostle + 0.5 * noise * normal();
    const pack = 9 * Math.sin(row / 47 + phase) + 5 * Math.sin(row / 11 + 2 * phase) + jostle;
    const lead = 0.8 + 0.6 * Math.sin(row / 90 + phase) + 0.25 * random();
    x[row] = row / 10;
    leader[row] = 20 + pack;
    chaser[row] = 20 + pack - Math.max(0.15, lead);
  }
  return {
    x,
    first: { name: "chaser", values: chaser, interpolation: "linear" },
    second: { name: "leader", values: leader, interpolation: "linear" },
    event: "overtake",
    tick: 10,
    unit: "m",
    digits: 1,
    formatX: minutesAndSeconds,
    budget: { min: 4, max: 240, initial: 36 },
  };
}

function speedTrap(seed: number, noise: number): Scenario {
  const rows = 1500;
  const random = seeded(seed);
  const x = new Float64Array(rows);
  const speed = new Float64Array(rows);
  const limit = new Float64Array(rows);
  const posted = [80, 50, 100, 60, 120, 80];
  const changes = posted.map((_, index) => (index === 0 ? 0 : Math.round((index + 0.5 * random() - 0.25) * 250)));
  let zone = 0;
  let current = 62;
  for (let row = 0; row < rows; row++) {
    while (zone + 1 < posted.length && row >= changes[zone + 1]) {
      zone++;
    }
    const target = posted[zone] - 9 + 3 * Math.sin(row / 31);
    current += (target - current) * (target < current ? 0.07 : 0.025);
    x[row] = row;
    limit[row] = posted[zone];
    speed[row] = current + 2 * (random() - 0.5) * 2 * noise;
  }
  for (let burst = 0; burst < 7; burst++) {
    const center = Math.round(rows * ((burst + 0.2 + 0.6 * random()) / 7));
    const over = limit[center] + 4 + 9 * random() - speed[center];
    for (let row = Math.max(0, center - 12); row < Math.min(rows, center + 13); row++) {
      speed[row] += over * bell(row - center, 2.2);
    }
  }
  const tunnel = Math.round(rows * (0.36 + 0.1 * random()));
  speed.fill(Number.NaN, tunnel, tunnel + 70);
  return {
    x,
    first: { name: "speed", values: speed, interpolation: "linear" },
    second: { name: "limit", values: limit, interpolation: "stepAfter" },
    event: "speeding",
    tick: 120,
    unit: "km/h",
    digits: 0,
    formatX: minutesAndSeconds,
    budget: { min: 4, max: 400, initial: 70 },
  };
}

function clipping(seed: number, noise: number): Scenario {
  const rows = 1200;
  const random = seeded(seed);
  const normal = gaussian(random);
  const x = new Float64Array(rows);
  const wave = new Float64Array(rows);
  const ceiling = new Float64Array(rows).fill(0.5);
  const hits = Array.from({ length: 7 }, (_, hit) => ({
    start: rows * ((hit + 0.1 + 0.4 * random()) / 7),
    loudness: 0.62 + 0.4 * random(),
  }));
  for (let row = 0; row < rows; row++) {
    let envelope = 0.12 + 0.05 * Math.sin(row / 60);
    for (const { start, loudness } of hits) {
      if (row > start) {
        envelope += loudness * Math.min(1, (row - start) / 8) * Math.exp(-(row - start) / 38);
      }
    }
    x[row] = row / 8;
    wave[row] = envelope * (0.8 * Math.sin(row / 2.1) + 0.3 * Math.sin(row / 5.3)) + 0.02 * noise * normal();
  }
  return {
    x,
    first: { name: "sound", values: wave, interpolation: "linear" },
    second: { name: "ceiling", values: ceiling, interpolation: "linear" },
    event: "clipping",
    unit: "",
    digits: 2,
    tick: 10,
    formatX: (milliseconds) => `${Math.round(milliseconds)}ms`,
    budget: { min: 4, max: 400, initial: 64 },
  };
}

function stormTide(seed: number, noise: number): Scenario {
  const rows = 1440;
  const random = seeded(seed);
  const x = new Float64Array(rows);
  const water = new Float64Array(rows);
  const wall = new Float64Array(rows);
  const landfall = rows * (0.5 + 0.1 * random());
  const raised = [Math.round(landfall - 260), Math.round(landfall - 70)];
  let swell = 0;
  for (let row = 0; row < rows; row++) {
    swell = 0.55 * swell + 0.12 * noise * (random() - 0.5);
    const storm = bell(row - landfall, 330);
    x[row] = row / 30;
    water[row] = 2 + 0.9 * Math.sin((2 * Math.PI * row) / 372) + 1.5 * storm + swell * (0.6 + 2.4 * storm);
    wall[row] = row < raised[0] ? 3.15 : row < raised[1] ? 3.7 : 4.35;
  }
  for (let wave = 0; wave < 6; wave++) {
    const center = Math.round(landfall + (random() - 0.5) * 900);
    const over = wall[center] + 0.12 + 0.3 * random() - water[center];
    for (let row = center - 8; row < center + 9; row++) {
      water[row] += Math.max(0, over) * bell(row - center, 2.4);
    }
  }
  return {
    x,
    first: { name: "water", values: water, interpolation: "linear" },
    second: { name: "sea wall", values: wall, interpolation: "stepAfter" },
    event: "flooding",
    unit: "m",
    digits: 2,
    tick: 6,
    formatX: (hours) => `${Math.floor(hours)}h`,
    budget: { min: 4, max: 400, initial: 120 },
  };
}

function blackout(seed: number, noise: number): Scenario {
  const rows = 1440;
  const random = seeded(seed);
  const normal = gaussian(random);
  const x = new Float64Array(rows);
  const demand = new Float64Array(rows);
  const supply = new Float64Array(rows);
  let drift = 0;
  for (let row = 0; row < rows; row++) {
    drift = 0.93 * drift + 0.16 * noise * normal();
    const day = 30 + 7 * bell(row - 500, 130) + 12 * bell(row - 1140, 150) - 6 * bell(row - 180, 170);
    x[row] = row / 60;
    demand[row] = day + drift;
    supply[row] = day + drift * 0.8 + 2 + 0.5 * Math.sin(row / 37);
  }
  for (let trip = 0; trip < 9; trip++) {
    const start = Math.round(rows * ((trip + 0.2 + 0.6 * random()) / 9));
    const lost = 2.6 + 1.8 * random();
    for (let row = start; row < Math.min(rows, start + 16); row++) {
      supply[row] -= lost * Math.exp(-(row - start) / 3);
    }
  }
  const outage = Math.round(rows * (0.2 + 0.08 * random()));
  supply.fill(Number.NaN, outage, outage + 75);
  return {
    x,
    first: { name: "demand", values: demand, interpolation: "linear" },
    second: { name: "supply", values: supply, interpolation: "linear" },
    event: "blackout",
    unit: "GW",
    digits: 1,
    tick: 2,
    formatX: (hours) =>
      `${String(Math.floor(hours)).padStart(2, "0")}:${String(Math.floor((hours * 60) % 60)).padStart(2, "0")}`,
    budget: { min: 4, max: 400, initial: 50 },
  };
}

function fiveReadings(): Scenario {
  return {
    x: Float64Array.of(0, 1, 2, 3, 4),
    first: { name: "a", values: Float64Array.of(0, 6, 1, 9, 9), interpolation: "linear" },
    second: { name: "b", values: Float64Array.of(3, 8, 3, 11, 11), interpolation: "linear" },
    event: "a above b",
    unit: "",
    digits: 1,
    tick: 1,
    formatX: String,
    budget: { min: 2, max: 5, initial: 3 },
  };
}

export const SCENARIOS: readonly ScenarioKind[] = [
  { id: "speed", name: "speed trap", random: true, build: speedTrap },
  { id: "race", name: "photo finish", random: true, build: photoFinish },
  { id: "sound", name: "clipping", random: true, build: clipping },
  { id: "tide", name: "storm tide", random: true, build: stormTide },
  { id: "blackout", name: "blackout", random: true, build: blackout },
  { id: "five", name: "five readings", random: false, build: fiveReadings },
];

/** How many rows on each side of a pull move with it. */
function reach(rows: number): number {
  return Math.ceil(rows / 300);
}

export function pulled(scenario: Scenario, pulls: readonly Pull[]): Scenario {
  if (pulls.length === 0) {
    return scenario;
  }
  const values = scenario.first.values.slice();
  const width = reach(values.length);
  for (const { row, delta } of pulls) {
    for (let near = Math.max(0, row - width + 1); near < Math.min(values.length, row + width); near++) {
      values[near] += delta * (1 - Math.abs(near - row) / width);
    }
  }
  return { ...scenario, first: { ...scenario.first, values } };
}

export function datasetInput({ x, first, second }: Scenario): DatasetInput {
  return {
    x,
    series: [first, second].map(({ values, interpolation }) => ({ values, interpolation })),
  };
}
