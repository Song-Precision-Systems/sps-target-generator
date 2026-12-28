import {
  Circle, CircleDot, Crosshair, Diamond, Grid2x2, Grid3x3, Grip, Ruler, RulerDimensionLine,
  Square, Target, type LucideIcon,
} from "lucide-react";
import { memo, useEffect, useRef } from "react";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import type { Field, View } from "../../lib/api";
import { settle } from "../../lib/motion";
import { TEXT_AND_INK } from "../../lib/sections";
import { useActions, useApp } from "../../lib/store";
import { FieldRow } from "../Fields";
import { Section, Tip } from "../Controls";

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

const Tile = memo(function Tile({ s }: { s: View["styles"][number] }) {
  const Icon = ICONS[s.key] ?? Crosshair;
  return (
    <Tip text={s.help}>
      {/* Keeps the tooltip's own state off the tile. */}
      <span className="flex">
        <ToggleGroupItem
          value={s.key}
          className="h-17 min-w-0 flex-1 flex-col gap-1.5 px-1 font-normal whitespace-normal [&_svg]:size-5!"
        >
          <Icon strokeWidth={1.5} />
          <span className="flex h-7 items-center text-[0.6875rem]/[14px]">{s.label}</span>
        </ToggleGroupItem>
      </span>
    </Tip>
  );
});

/** Tiles in one row. */
const ACROSS = 3;

function Styles() {
  const { view } = useApp();
  const { edit } = useActions();
  const list = useRef<HTMLDivElement>(null);
  const first = useRef(view.style);
  useEffect(() => {
    if (first.current === view.style) return;
    first.current = view.style;
    const tile = list.current?.querySelector("[data-state=on]");
    if (tile) settle(tile);
  }, [view.style]);
  return (
    <ToggleGroup
      ref={list}
      type="single"
      // 3px between them, so that each is a whole 88px wide.
      spacing={0.75}
      aria-label="Target"
      value={view.style}
      onValueChange={(key) => key && void edit("/style", key)}
      // Up and down go to the tile above or below.
      onKeyDownCapture={(e) => {
        const by = { ArrowUp: -ACROSS, ArrowDown: ACROSS }[e.key];
        if (!by || !list.current) return;
        const tiles = [...list.current.querySelectorAll<HTMLElement>("button")];
        tiles[tiles.findIndex((t) => t === document.activeElement) + by]?.focus();
        e.preventDefault();
        e.stopPropagation();
      }}
      className="grid w-full grid-cols-3 items-stretch"
    >
      {view.styles.map((s) => (
        <Tile key={s.key} s={s} />
      ))}
    </ToggleGroup>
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
  const middle = (f: Field) => f.id.startsWith("/aim/centre/");
  const aim = (f: Field) => f.id.startsWith("/aim/") && !middle(f);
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
      {group(view.title, all.filter((f) => !aim(f) && !middle(f) && !looks(f) && !zeroing(f)))}
      {group("Aim Point", all.filter(aim))}
      {group("Center Aim Point", all.filter(middle))}
      {group("Zeroing", all.filter(zeroing))}
      {group("Text and Ink", all.filter(looks))}
    </>
  );
}
