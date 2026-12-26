import {
  Circle, CircleDot, Crosshair, Diamond, Grid2x2, Grid3x3, Grip, Ruler, RulerDimensionLine,
  Square, Target, type LucideIcon,
} from "lucide-react";
import { memo, useEffect, useId, useRef, useState } from "react";
import type { View } from "../lib/api";
import { cn } from "../lib/cn";
import { settle } from "../lib/motion";
import { useActions, useApp } from "../lib/store";
import { Choices, FieldList, Row } from "./fields";
import { Chip, Info, Section } from "./ui";

const ICONS: Record<string, LucideIcon> = {
  sight_in: Crosshair,
  dot_drill: Grip,
  load_dev: CircleDot,
  tall_target: Ruler,
  box_test: Square,
  multi_bull: Target,
  aim_grid: Diamond,
  ladder: RulerDimensionLine,
  steel: Circle,
  plate_rack: Grid2x2,
  blank: Grid3x3,
};

type StyleRow = View["styles"][number];

const StyleCard = memo(function StyleCard({ s, on }: { s: StyleRow; on: boolean }) {
  const { edit, showPane } = useActions();
  const Icon = ICONS[s.key] ?? Crosshair;
  return (
    <div className="relative">
      <button
        type="button"
        aria-pressed={on}
        onClick={() => {
          showPane("target");
          void edit("/style", s.key);
        }}
        className={cn(
          "flex items-center gap-3 w-full rounded-[6px] border border-transparent p-2 pr-8 text-left transition-colors duration-150 hover:bg-raised",
          on && "border-edge bg-raised",
        )}
      >
        <span className="grid size-9 shrink-0 place-items-center rounded-[4px] bg-paper text-ink">
          <Icon size={20} strokeWidth={1.75} />
        </span>
        <span className="min-w-0 flex-1">
          <span className="block truncate text-sm font-medium text-fg">{s.label}</span>
          <span className="block truncate text-xs text-dim">{s.summary}</span>
        </span>
      </button>
      <Info label={s.label} text={s.help} className="absolute top-1/2 right-2 -mt-[7px]" />
    </div>
  );
});

function Styles() {
  const { view } = useApp();
  const list = useRef<HTMLDivElement>(null);
  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    const card = list.current?.querySelector("[aria-pressed=true]");
    if (card) settle(card);
  }, [view.style]);
  return (
    <div ref={list} className="-mx-2 flex flex-col gap-0.5">
      {view.styles.map((s) => (
        <StyleCard key={s.key} s={s} on={s.key === view.style} />
      ))}
    </div>
  );
}

/** One size in every unit at the open target's distance. */
function Converter() {
  const { view } = useApp();
  const { run } = useActions();
  const id = useId();
  // What is being typed. Null = show the size itself.
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [size, rows] = view.converter;
  return (
    <Section title="Conversions">
      <Row
        label={`Size at ${view.distance}`}
        help="Type a size, such as 1 in, 25 mm, 1 MOA or 0.1 MIL, to see it in every unit at your distance."
        error={error}
        htmlFor={id}
      >
        <input
          id={id}
          value={draft ?? size}
          aria-invalid={!!error}
          spellCheck={false}
          autoComplete="off"
          onFocus={(e) => e.target.select()}
          onChange={(e) => {
            const text = e.target.value;
            setDraft(text);
            void run("convert", { text }).then((e) => setError(text.trim() ? (e ?? "") : ""));
          }}
          onBlur={() => {
            setDraft(null);
            setError("");
          }}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          className="-mr-1.5 h-7 min-w-0 flex-1 rounded-[4px] bg-transparent px-1.5 text-right font-mono text-[13px] text-ellipsis text-fg hover:bg-raised focus:bg-raised focus-visible:outline-offset-0"
        />
      </Row>
      {rows.map((r) => (
        <Row key={r.label} label={r.label} help={r.help}>
          <span className="min-w-0 truncate font-mono text-[13px] text-fg select-text">{r.value}</span>
        </Row>
      ))}
    </Section>
  );
}

export function LeftPanel() {
  const { view, edit } = useApp();
  return (
    <>
      <Section title="Targets">
        <Styles />
      </Section>
      <Section title="Units">
        <div className="flex flex-col gap-2.5 pb-1">
          {view.units.map((f) => (
            <div key={f.id}>
              <div className="mb-1 flex items-center gap-1.5">
                <p className="text-[13px] text-dim">{f.label}</p>
                <Info label={f.label} text={f.help} />
              </div>
              <Choices field={f} label={f.label} />
            </div>
          ))}
        </div>
      </Section>
      <Section title="Grid">
        <Row label="Scale to Angle" help="Sets the grid square to an exact angle at your distance.">
          <span className="flex gap-1.5">
            {view.angle_squares.map((v) => (
              <Chip key={v} className="font-mono" onClick={() => void edit("/grid/square", v)}>
                {v}
              </Chip>
            ))}
          </span>
        </Row>
        <FieldList fields={view.grid} />
      </Section>
      <Converter />
    </>
  );
}
