import { Moon, Sun } from "lucide-react";
import { Dataset } from "nonfic-js";
import { type ReactNode, useCallback, useEffect, useMemo, useState } from "react";
import { type ChartError, ERROR_KINDS } from "./audit.ts";
import { datasetInput, type Pull, pulled, SCENARIOS, type Scenario } from "./datasets.ts";
import type { Picture, View } from "./draw.ts";
import { CheckRow, Folder, PanelButton, Segments, SelectRow, SliderRow } from "./panel.tsx";
import { type Side, Stage } from "./Stage.tsx";
import { type Rules, reduceAlone, reduceTogether } from "./scene.ts";
import { useTheme } from "./theme.ts";

const VIEWS: readonly View[] = ["lines", "gap", "ring", "tape", "harp"];
const SIDES: readonly Side[] = ["lttb", "split", "nonfic"];

function linked<Id extends string>(name: string, ids: readonly Id[]): Id {
  const value = new URLSearchParams(location.search).get(name);
  return ids.find((id) => id === value) ?? ids[0];
}

interface Built {
  scenario: Scenario;
  dataset: Dataset;
}

/** The last dataset built. It is freed once `scenario` moves on, so use it only while the two match. */
function useDataset(scenario: Scenario): Built | undefined {
  const [built, setBuilt] = useState<Built>();
  useEffect(() => {
    const dataset = new Dataset(datasetInput(scenario));
    setBuilt({ scenario, dataset });
    return () => dataset.free();
  }, [scenario]);
  return built;
}

function extent({ x, first, second }: Scenario): Pick<Picture, "range" | "reach"> {
  let low = Number.POSITIVE_INFINITY;
  let high = Number.NEGATIVE_INFINITY;
  let below = 0;
  let above = 0;
  for (let row = 0; row < x.length; row++) {
    for (const value of [first.values[row], second.values[row]]) {
      if (!Number.isNaN(value)) {
        low = Math.min(low, value);
        high = Math.max(high, value);
      }
    }
    const gap = first.values[row] - second.values[row];
    if (!Number.isNaN(gap)) {
      below = Math.max(below, -gap);
      above = Math.max(above, gap);
    }
  }
  // A chart can invent an event the data never has, and that needs room too.
  return { range: [low, high], reach: [below, above === 0 ? below : Math.max(above, below / 2)] };
}

export function App() {
  const { dark, palette, setDark } = useTheme();
  const [kindId, setKindId] = useState(() =>
    linked(
      "data",
      SCENARIOS.map(({ id }) => id),
    ),
  );
  const [view, setView] = useState<View>(() => linked("view", VIEWS));
  const [side, setSide] = useState<Side | undefined>("split");
  const [seed, setSeed] = useState(1);
  const [noise, setNoise] = useState(1);
  const [budgets, setBudgets] = useState<Record<string, number>>({});
  const [rules, setRules] = useState<Rules>({ crossings: true, steps: true, extremes: true, expand: false });
  const [showData, setShowData] = useState(true);
  const [pulls, setPulls] = useState<readonly Pull[]>([]);

  const kind = SCENARIOS.find(({ id }) => id === kindId) ?? SCENARIOS[0];
  const original = useMemo(() => kind.build(seed, noise), [kind, seed, noise]);
  const scales = useMemo(() => extent(original), [original]);
  const scenario = useMemo(() => pulled(original, pulls), [original, pulls]);
  const budget = budgets[kind.id] ?? original.budget.initial;
  const setBudget = (next: number) => setBudgets({ ...budgets, [kind.id]: next });

  const built = useDataset(scenario);
  const alone = useMemo(() => reduceAlone(scenario, budget), [scenario, budget]);
  const together = useMemo(
    () => (built?.scenario === scenario ? reduceTogether(scenario, built.dataset, budget, rules) : undefined),
    [built, scenario, budget, rules],
  );
  const current = useMemo<Picture | undefined>(
    () => together && { scenario, ...scales, alone, together, view, showData },
    [scenario, scales, alone, together, view, showData],
  );
  const [picture, setPicture] = useState(current);
  if (current !== undefined && current !== picture) {
    setPicture(current);
  }

  const pull = useCallback((next: Pull, starting: boolean) => {
    setPulls((before) => [...(starting ? before : before.slice(0, -1)), next]);
  }, []);
  const undoPulls = useCallback(() => setPulls([]), []);

  if (picture === undefined) {
    return null;
  }
  const nonfic = picture.together;
  const keep = (name: keyof Rules) => (on: boolean) => setRules({ ...rules, [name]: on });

  return (
    <main className="flex min-h-dvh flex-col md:h-dvh md:flex-row">
      <section className="flex h-[58dvh] min-w-0 flex-col md:h-auto md:flex-1">
        <Stage picture={picture} palette={palette} side={side} onSide={setSide} onPull={pull} onReset={undoPulls} />
        <Legend picture={picture} />
      </section>

      <aside className="m-3 self-start overflow-hidden rounded-lg bg-card max-md:self-stretch md:max-h-[calc(100dvh-1.5rem)] md:w-72 md:shrink-0 md:overflow-y-auto">
        <header className="flex h-8 items-center justify-between pr-1.5 pl-3">
          <h1 className="font-semibold">
            <a
              href="https://github.com/Yugveer06/nonfic"
              className="rounded-sm underline-offset-4 outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/60"
            >
              nonfic
            </a>
          </h1>
          <button
            type="button"
            aria-label="Toggle dark mode"
            className="grid size-6 place-items-center rounded-sm text-muted-foreground outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring/60"
            onClick={() => setDark(!dark)}
          >
            {dark ? <Sun className="size-3.5" /> : <Moon className="size-3.5" />}
          </button>
        </header>

        <Folder title="view">
          <Segments label="view" value={view} options={VIEWS} onChange={setView} />
          {view !== "tape" && (
            <>
              <Segments label="side" value={side} options={SIDES} onChange={setSide} />
              <CheckRow label="real data" checked={showData} onChange={setShowData} />
            </>
          )}
        </Folder>

        <Folder title="data">
          <SelectRow
            label="set"
            value={kind.id}
            options={SCENARIOS}
            onChange={(id) => {
              setKindId(id);
              undoPulls();
            }}
          />
          <SliderRow
            label="points"
            value={budget}
            min={original.budget.min}
            max={original.budget.max}
            step={1}
            onChange={setBudget}
          />
          <SliderRow
            label="noise"
            value={noise}
            min={0}
            max={3}
            step={0.1}
            digits={1}
            disabled={!kind.random}
            onChange={setNoise}
          />
          <div className="grid grid-cols-2 gap-1">
            <PanelButton
              disabled={!kind.random}
              onClick={() => {
                setSeed(seed + 1);
                undoPulls();
              }}
            >
              new data
            </PanelButton>
            <PanelButton disabled={pulls.length === 0} onClick={undoPulls}>
              undo pulls
            </PanelButton>
          </div>
        </Folder>

        <Folder title="keep">
          <CheckRow label={original.event} checked={rules.crossings} onChange={keep("crossings")} />
          <CheckRow
            label="steps"
            checked={rules.steps}
            disabled={original.second.interpolation !== "stepAfter"}
            onChange={keep("steps")}
          />
          <CheckRow label="extremes" checked={rules.extremes} onChange={keep("extremes")} />
          <CheckRow label="go over" checked={rules.expand} onChange={keep("expand")} />
        </Folder>

        <Folder title="wrong">
          <Results lttb={picture.alone.errors} nonfic={"errors" in nonfic ? nonfic.errors : undefined} />
        </Folder>

        <Folder title="rows">
          <Spending lttb={picture.alone.distinctRows} nonfic={nonfic} />
          {"required" in nonfic &&
            (nonfic.required <= original.budget.max ? (
              <PanelButton onClick={() => setBudget(nonfic.required)}>use {nonfic.required} points</PanelButton>
            ) : (
              <PanelButton onClick={() => keep("expand")(true)}>go over</PanelButton>
            ))}
        </Folder>
      </aside>
    </main>
  );
}

function Legend({ picture: { scenario, view } }: { picture: Picture }) {
  const marks =
    view === "harp"
      ? [
          { name: "same moment", mark: "h-2.5 w-0.5! mx-1 bg-tied" },
          { name: "only one line", mark: "h-2.5 w-0.5! mx-1 bg-invented" },
        ]
      : [
          { name: "happened, not drawn", mark: "h-2.5 bg-lost" },
          { name: "drawn, never happened", mark: "h-2.5 bg-invented" },
        ];
  return (
    <ul className="flex flex-wrap gap-x-5 gap-y-1 px-12 pt-1 pb-4 text-muted-foreground">
      {[
        { name: scenario.first.name, mark: "h-0.5 bg-first" },
        { name: scenario.second.name, mark: "h-0.5 bg-second" },
        ...marks,
      ].map(({ name, mark }) => (
        <li key={name} className="flex items-center gap-2">
          <span className={`w-3 rounded-[1px] ${mark}`} />
          {name}
        </li>
      ))}
    </ul>
  );
}

function Comparison({ children }: { children: ReactNode }) {
  return (
    <table className="w-full table-fixed text-right tabular-nums">
      <thead className="text-muted-foreground">
        <tr className="h-5">
          <td />
          <th className="pr-2 font-normal">lttb</th>
          <th className="pr-2 font-normal">nonfic</th>
        </tr>
      </thead>
      <tbody>{children}</tbody>
    </table>
  );
}

function ComparisonRow({ label, children }: { label: string; children: ReactNode }) {
  return (
    <tr className="h-5">
      <th className="text-left font-normal text-muted-foreground">{label}</th>
      {children}
    </tr>
  );
}

type Errors = readonly ChartError[];

function Results({ lttb, nonfic }: { lttb: Errors; nonfic: Errors | undefined }) {
  return (
    <Comparison>
      {ERROR_KINDS.map((kind) => (
        <ComparisonRow key={kind} label={kind}>
          <Count kind={kind} errors={lttb} />
          <Count kind={kind} errors={nonfic} />
        </ComparisonRow>
      ))}
    </Comparison>
  );
}

function Spending({ lttb, nonfic }: { lttb: number; nonfic: Picture["together"] }) {
  const kept = "errors" in nonfic ? nonfic : undefined;
  const required = "errors" in nonfic ? nonfic.protectedRows : nonfic.required;
  const spending = [
    { label: "required", alone: undefined, together: required },
    { label: "shape", alone: lttb, together: kept && kept.distinctRows - required },
    { label: "total", alone: lttb, together: kept?.distinctRows },
  ];
  return (
    <Comparison>
      {spending.map(({ label, alone, together }) => (
        <ComparisonRow key={label} label={label}>
          <td className="pr-2">{alone ?? "–"}</td>
          <td className="pr-2">{together ?? "–"}</td>
        </ComparisonRow>
      ))}
    </Comparison>
  );
}

function Count({ kind, errors }: { kind: ChartError["kind"]; errors: Errors | undefined }) {
  const count = errors?.filter((error) => error.kind === kind).length;
  const color = !count ? "text-muted-foreground" : kind === "missed" ? "text-lost" : "text-invented";
  return <td className={`pr-2 ${color}`}>{count ?? "–"}</td>;
}
