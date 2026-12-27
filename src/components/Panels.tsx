import {
  Calculator, Crosshair, Download, FileText, Grid3x3, LayoutGrid, PanelTop, Settings, Star, TableProperties,
  X, type LucideIcon,
} from "lucide-react";
import type { ComponentType } from "react";
import { cn } from "cn";
import { isLeft, TITLES, type Left, type Right, type Section } from "../lib/sections";
import { useApp, type Side } from "../lib/store";
import { IconButton } from "./parts";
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
        "relative z-40 flex w-11 shrink-0 flex-col items-center gap-1 bg-sidebar py-2",
        side === "left" ? "line-r" : "line-l",
      )}
    >
      {(side === "left" ? LEFT : RIGHT).map(([section, name, icon]) => (
        <span key={section} className="relative flex">
          <IconButton
            icon={icon}
            name={name}
            side={side === "left" ? "right" : "left"}
            pressed={lit === section}
            onClick={() => (now === section ? close(side) : open(section))}
          />
          {section === "settings" && update.state === "ready" && lit !== "settings" && (
            <span
              aria-label="Update Ready"
              className="pointer-events-none absolute top-1 right-1 size-1.5 rounded-full bg-primary"
            />
          )}
        </span>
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
        "flex w-75 shrink-0 flex-col bg-background",
        isLeft(section) ? "border-r" : "border-l",
        narrow && "absolute inset-y-0 z-30",
        narrow && (isLeft(section) ? "left-11" : "right-11"),
      )}
    >
      <header className="flex line-b h-9 shrink-0 items-center justify-between pr-1 pl-4">
        <h2 className="text-xs font-medium">{title}</h2>
        <IconButton icon={X} name="Close Panel" onClick={() => close(side)} />
      </header>
      <div key={section} className="panel-scroll min-h-0 flex-1">
        <Body />
      </div>
    </aside>
  );
}
