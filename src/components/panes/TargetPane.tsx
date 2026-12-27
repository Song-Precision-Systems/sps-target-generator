import {
  Circle, CircleDot, Crosshair, Diamond, Grid2x2, Grid3x3, Grip, Ruler, RulerDimensionLine,
  Square, Target, type LucideIcon,
} from "lucide-react";
import { memo, useEffect, useRef } from "react";
import type { Field, View } from "../../lib/api";
import { settle } from "../../lib/motion";
import { TEXT_AND_INK } from "../../lib/sections";
import { useActions, useApp } from "../../lib/store";
import { FieldRow } from "../fields";
import { Section, Tip } from "../ui";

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

const Tile = memo(function Tile({ s, on }: { s: View["styles"][number]; on: boolean }) {
  const { edit } = useActions();
  const Icon = ICONS[s.key] ?? Crosshair;
  return (
    <Tip text={s.help}>
      <button
        type="button"
        aria-pressed={on}
        onClick={() => void edit("/style", s.key)}
        className="flex h-19 w-full flex-col items-center gap-1.5 rounded-[6px] px-1 pt-2.5 text-center text-dim transition-colors duration-150 hover:bg-raised hover:text-fg focus-visible:-outline-offset-2 aria-pressed:bg-bone aria-pressed:text-ink"
      >
        <Icon size={20} strokeWidth={1.5} className="shrink-0" />
        <span className="flex h-7 items-center text-[11px]/[14px]">{s.label}</span>
      </button>
    </Tip>
  );
});

function Styles() {
  const { view } = useApp();
  const list = useRef<HTMLDivElement>(null);
  const first = useRef(view.style);
  useEffect(() => {
    if (first.current === view.style) return;
    first.current = view.style;
    const tile = list.current?.querySelector("[aria-pressed=true]");
    if (tile) settle(tile);
  }, [view.style]);
  return (
    <div ref={list} className="-mx-1.5 grid grid-cols-3 gap-1 pb-1 [&>span]:flex">
      {view.styles.map((s) => (
        <Tile key={s.key} s={s} on={s.key === view.style} />
      ))}
    </div>
  );
}

/** What the zeroing dot goes by, next to its switch. */
const ZEROING = [
  "/options/sight/zero", "/distance", "/options/sight/scope_height", "/options/sight/zero_distance",
  "/options/sight/speed", "/options/sight/zero_dot",
];

/** Which target, and how it looks. Where it goes is under Layout. */
export function TargetPane() {
  const { view } = useApp();
  const all = view.options.filter((f) => !f.id.startsWith("/layout/") || TEXT_AND_INK.includes(f.id));
  const aim = (f: Field) => f.id.startsWith("/aim/");
  const looks = (f: Field) => TEXT_AND_INK.includes(f.id);
  const zeroing = (f: Field) => ZEROING.includes(f.id);
  const group = (title: string, fields: Field[]) =>
    fields.length > 0 && (
      <Section title={title}>
        {fields.map((f) => (
          <FieldRow key={f.id} field={f} />
        ))}
      </Section>
    );
  return (
    <>
      <Section>
        <Styles />
      </Section>
      {group(view.title, all.filter((f) => !aim(f) && !looks(f) && !zeroing(f)))}
      {group("Aim Point", all.filter(aim))}
      {group("Zeroing", all.filter(zeroing))}
      {group("Text and Ink", all.filter(looks))}
    </>
  );
}
