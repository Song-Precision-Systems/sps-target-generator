import {
  Calculator, Crosshair, Download, FileText, Grid3x3, LayoutGrid, PanelTop, Settings, Star, TableProperties,
  X, type LucideIcon,
} from "lucide-react";
import type { ComponentType } from "react";
import { cn } from "cn";
import { Button } from "@/components/ui/button";
import { isInner, isLeft, TITLES, type Left, type Right, type SectionId } from "../lib/sections";
import { useApp, type Side } from "../lib/store";
import { IconButton } from "./Controls";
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

const PANES: Record<SectionId, ComponentType> = {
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

const LEFT: [Left, LucideIcon][] = [
  ["target", Crosshair],
  ["layout", LayoutGrid],
  ["grid", Grid3x3],
  ["header", PanelTop],
  ["card", TableProperties],
  ["paper", FileText],
];
const RIGHT: [Right, LucideIcon][] = [
  ["export", Download],
  ["presets", Star],
  ["units", Calculator],
  ["settings", Settings],
];

/** One button for each section. Pressing the open one closes it. */
export function Rail({ side }: { side: Side }) {
  const { view, left, right, open, close, update } = useApp();
  const onLeft = (side === "left") !== view.app.swap_bars;
  const now = side === "left" ? left : right;
  const lit = isInner(now) ? "settings" : now;
  return (
    <nav
      aria-label={side === "left" ? "Sheet" : "Tools"}
      data-side={side}
      className={cn(
        "relative z-40 flex w-11 shrink-0 flex-col items-center gap-1 bg-sidebar py-2",
        onLeft ? "line-r" : "line-l",
      )}
    >
      {(side === "left" ? LEFT : RIGHT).map(([section, icon]) => (
        <span key={section} className="relative flex">
          <IconButton
            icon={icon}
            name={TITLES[section]}
            side={onLeft ? "right" : "left"}
            pressed={lit === section}
            onClick={() => (now === section ? close(side) : open(section))}
          />
          {section === "settings" && update.state === "ready" && lit !== "settings" && (
            <span
              role="img"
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
  const { view, left, right, close, back, narrow } = useApp();
  const section = side === "left" ? left : right;
  if (!section) return null;
  const Body = PANES[section];
  const title = TITLES[section];
  const onLeft = isLeft(section) !== view.app.swap_bars;
  return (
    <aside
      aria-label={title}
      data-side={side}
      // 270px inside, so that halves and thirds of it are whole pixels.
      className={cn(
        "flex w-75.5 shrink-0 flex-col bg-background",
        onLeft ? "line-r" : "line-l",
        narrow && "absolute inset-y-0 z-30",
        narrow && (onLeft ? "left-11" : "right-11"),
      )}
    >
      <header className="flex line-b h-9 shrink-0 items-center justify-between pr-1 pl-4">
        <h2 className="text-xs font-medium">{title}</h2>
        <div className="flex items-center gap-1">
          {isInner(section) && <Button variant="ghost" onClick={back}>Back</Button>}
          <IconButton icon={X} name="Close Panel" onClick={() => close(side)} />
        </div>
      </header>
      <div key={section} className="panel-scroll min-h-0 flex-1">
        <Body />
      </div>
    </aside>
  );
}
