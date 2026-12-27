import {
  Calculator, Crosshair, Download, FileText, Grid3x3, LayoutGrid, PanelTop, Settings, Star, TableProperties,
  X, type LucideIcon,
} from "lucide-react";
import type { ComponentType } from "react";
import { cn } from "../lib/cn";
import { isLeft, TITLES, type Left, type Right, type Section } from "../lib/sections";
import { useApp, type Side } from "../lib/store";
import { AboutPane } from "./panes/AboutPane";
import { CardPane } from "./panes/CardPane";
import { ExportPane } from "./panes/ExportPane";
import { GridPane } from "./panes/GridPane";
import { HeaderPane } from "./panes/HeaderPane";
import { LayoutPane } from "./panes/LayoutPane";
import { PaperPane } from "./panes/PaperPane";
import { PresetsPane } from "./panes/PresetsPane";
import { SettingsPane } from "./panes/SettingsPane";
import { TargetPane } from "./panes/TargetPane";
import { UnitsPane } from "./panes/UnitsPane";
import { UpdatesPane } from "./panes/UpdatesPane";

const PANES: Record<Section, ComponentType> = {
  target: TargetPane,
  layout: LayoutPane,
  grid: GridPane,
  header: HeaderPane,
  card: CardPane,
  paper: PaperPane,
  export: ExportPane,
  presets: PresetsPane,
  units: UnitsPane,
  settings: SettingsPane,
  updates: UpdatesPane,
  about: AboutPane,
};

type Tab<S> = [section: S, name: string, icon: LucideIcon];

const LEFT: Tab<Left>[] = [
  ["target", "Target", Crosshair],
  ["layout", "Layout", LayoutGrid],
  ["grid", "Grid", Grid3x3],
  ["header", "Header", PanelTop],
  ["card", "Card", TableProperties],
  ["paper", "Paper", FileText],
];
const RIGHT: Tab<Right>[] = [
  ["export", "Export", Download],
  ["presets", "Presets", Star],
  ["units", "Units", Calculator],
  ["settings", "Settings", Settings],
];

/** One button for each section. Pressing the open one closes it. */
export function Rail({ side }: { side: Side }) {
  const { left, right, open, close, update } = useApp();
  const now = side === "left" ? left : right;
  // These two have no button of their own.
  const lit = now === "updates" || now === "about" ? "settings" : now;
  return (
    <nav
      aria-label={side === "left" ? "Sheet" : "Tools"}
      className={cn(
        "relative z-40 flex w-16 shrink-0 flex-col gap-1 border-line bg-panel p-1.5",
        side === "left" ? "border-r" : "border-l",
      )}
    >
      {(side === "left" ? LEFT : RIGHT).map(([section, name, Icon]) => (
        <button
          key={section}
          type="button"
          aria-pressed={lit === section}
          onClick={() => (now === section ? close(side) : open(section))}
          className="relative flex h-13 w-full flex-col items-center justify-center gap-1 rounded-[6px] text-dim transition-colors duration-150 hover:bg-raised hover:text-fg focus-visible:-outline-offset-2 aria-pressed:bg-bone aria-pressed:text-ink"
        >
          <Icon size={18} strokeWidth={1.5} />
          <span className="text-[11px]/[14px]">{name}</span>
          {section === "settings" && update.state === "ready" && lit !== "settings" && (
            <span aria-label="Update Ready" className="absolute top-2 right-3 size-1.5 rounded-full bg-bone" />
          )}
        </button>
      ))}
    </nav>
  );
}

/** The section that is open on one side. */
export function Panel({ side }: { side: Side }) {
  const { left, right, close, narrow } = useApp();
  const section = side === "left" ? left : right;
  if (!section) return null;
  const Body = PANES[section];
  const title = TITLES[section];
  return (
    <aside
      aria-label={title}
      className={cn(
        "flex w-[300px] shrink-0 flex-col border-line bg-panel",
        isLeft(section) ? "border-r" : "border-l",
        narrow && "absolute inset-y-0 z-30",
        narrow && (isLeft(section) ? "left-16" : "right-16"),
      )}
    >
      <div className="flex line-below h-11 shrink-0 items-center justify-between pr-2 pl-4">
        <h2 className="text-sm font-medium">{title}</h2>
        <button
          type="button"
          aria-label={`Close ${title}`}
          onClick={() => close(side)}
          className="grid size-7 place-items-center rounded-[4px] text-dim hover:bg-raised hover:text-fg"
        >
          <X size={16} strokeWidth={1.5} />
        </button>
      </div>
      <div key={section} className="panel-scroll min-h-0 flex-1 pb-4">
        <Body />
      </div>
    </aside>
  );
}
