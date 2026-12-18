import { ChevronDown } from "lucide-react";
import { type PointerEvent, type ReactNode, useId, useRef, useState } from "react";
import { Checkbox } from "@/components/ui/checkbox";
import { Collapsible, CollapsibleContent, CollapsibleTrigger } from "@/components/ui/collapsible";
import { Input } from "@/components/ui/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";

export function Folder({ title, children }: { title: string; children: ReactNode }) {
  return (
    <Collapsible defaultOpen>
      <CollapsibleTrigger className="group flex h-7 w-full items-center justify-between bg-muted px-3 font-medium outline-none hover:brightness-105 focus-visible:ring-2 focus-visible:ring-ring/60 focus-visible:ring-inset">
        {title}
        <ChevronDown className="size-3.5 text-muted-foreground transition-transform group-data-[state=closed]:-rotate-90" />
      </CollapsibleTrigger>
      <CollapsibleContent className="overflow-hidden data-[state=closed]:animate-collapsible-up data-[state=open]:animate-collapsible-down">
        <div className="grid gap-1 py-1.5 pr-1.5 pl-3">{children}</div>
      </CollapsibleContent>
    </Collapsible>
  );
}

function Row({ label, htmlFor, children }: { label: string; htmlFor?: string; children: ReactNode }) {
  return (
    <div className="grid min-h-6 grid-cols-[5.5rem_minmax(0,1fr)] items-center">
      <label htmlFor={htmlFor} className="text-muted-foreground">
        {label}
      </label>
      <div className="flex items-center gap-2">{children}</div>
    </div>
  );
}

interface NumberProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  digits?: number;
  disabled?: boolean;
  onChange: (value: number) => void;
}

/** A number to type, or to drag sideways by its grip. */
function NumberField({ label, value, min, max, step, digits = 0, disabled, onChange }: NumberProps) {
  const [draft, setDraft] = useState<string>();
  const grab = useRef<{ x: number; value: number } | undefined>(undefined);
  const change = (next: number) => {
    if (!Number.isNaN(next)) {
      onChange(Math.max(min, Math.min(max, Math.round(next / step) * step)));
    }
  };
  const drag = (event: PointerEvent) => {
    if (grab.current !== undefined) {
      const perPixel = Math.max(step / 4, (max - min) / 400);
      change(grab.current.value + (event.clientX - grab.current.x) * perPixel);
    }
  };
  const drop = () => {
    grab.current = undefined;
  };
  return (
    <div className="relative w-14 shrink-0">
      <Input
        aria-label={`${label} value`}
        inputMode="decimal"
        disabled={disabled}
        className="pl-3 text-right tabular-nums"
        value={draft ?? value.toFixed(digits)}
        onChange={(event) => setDraft(event.target.value)}
        onFocus={(event) => event.target.select()}
        onBlur={() => {
          if (draft !== undefined && draft.trim() !== "") {
            change(Number(draft));
          }
          setDraft(undefined);
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter") {
            event.currentTarget.blur();
          } else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
            event.preventDefault();
            setDraft(undefined);
            change(value + (event.key === "ArrowUp" ? step : -step));
          }
        }}
      />
      <div
        className="absolute inset-y-0 left-0 flex w-4 cursor-ew-resize touch-none items-center pl-1"
        onPointerDown={(event) => {
          if (!disabled) {
            event.currentTarget.setPointerCapture(event.pointerId);
            grab.current = { x: event.clientX, value };
          }
        }}
        onPointerMove={drag}
        onPointerUp={drop}
        onPointerCancel={drop}
      >
        <span className="h-3.5 w-0.5 rounded-full bg-muted" />
      </div>
    </div>
  );
}

export function SliderRow(props: NumberProps) {
  const { label, value, min, max, step, disabled, onChange } = props;
  return (
    <Row label={label}>
      <Slider
        aria-label={label}
        min={min}
        max={max}
        step={step}
        value={[value]}
        disabled={disabled}
        onValueChange={([next]) => next !== undefined && onChange(next)}
      />
      <NumberField {...props} />
    </Row>
  );
}

export function CheckRow({
  label,
  checked,
  disabled,
  onChange,
}: {
  label: string;
  checked: boolean;
  disabled?: boolean;
  onChange: (on: boolean) => void;
}) {
  const id = useId();
  return (
    <Row label={label} htmlFor={id}>
      <Checkbox id={id} checked={checked} disabled={disabled} onCheckedChange={(on) => onChange(on === true)} />
    </Row>
  );
}

export function SelectRow<Id extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: Id;
  options: readonly { id: Id; name: string }[];
  onChange: (id: Id) => void;
}) {
  const id = useId();
  return (
    <Row label={label} htmlFor={id}>
      <Select value={value} onValueChange={(next) => onChange(next as Id)}>
        <SelectTrigger id={id} className="w-full">
          <SelectValue />
        </SelectTrigger>
        <SelectContent position="popper">
          {options.map((option) => (
            <SelectItem key={option.id} value={option.id}>
              {option.name}
            </SelectItem>
          ))}
        </SelectContent>
      </Select>
    </Row>
  );
}

/** One choice out of a few. `value` may match none of them. */
export function Segments<Id extends string>({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: Id | undefined;
  options: readonly Id[];
  onChange: (id: Id) => void;
}) {
  return (
    <ToggleGroup
      type="single"
      aria-label={label}
      spacing={0}
      value={value ?? ""}
      onValueChange={(next) => next !== "" && onChange(next as Id)}
      className="w-full rounded-sm bg-input"
    >
      {options.map((option) => (
        <ToggleGroupItem
          key={option}
          value={option}
          className="h-6 min-w-0 flex-1 rounded-sm! px-1! text-xs font-normal text-muted-foreground transition-none data-[state=on]:bg-primary data-[state=on]:text-primary-foreground"
        >
          {option}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}

export function PanelButton({
  disabled,
  onClick,
  children,
}: {
  disabled?: boolean;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      className="h-6 w-full rounded-sm bg-primary px-2 text-primary-foreground outline-none hover:brightness-110 focus-visible:ring-2 focus-visible:ring-ring/60 disabled:pointer-events-none disabled:opacity-40"
      disabled={disabled}
      onClick={onClick}
    >
      {children}
    </button>
  );
}
