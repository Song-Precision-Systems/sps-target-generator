/* Where every setting is: what prints is on the left, tools are on the right. */

import type { Field, View } from "./api";

export type Left = "target" | "layout" | "grid" | "header" | "card" | "paper";
export type Right = "export" | "presets" | "units" | "settings" | "updates" | "about";
export type SectionId = Left | Right;

export const TITLES: Record<SectionId, string> = {
  target: "Target",
  layout: "Layout",
  grid: "Grid",
  header: "Header and Footer",
  card: "Data Card",
  paper: "Paper",
  export: "Export",
  presets: "Presets",
  units: "Units and Conversions",
  settings: "Settings",
  updates: "Updates",
  about: "About",
};

const LEFT: string[] = ["target", "layout", "grid", "header", "card", "paper"] satisfies Left[];
export const isLeft = (s: SectionId): s is Left => LEFT.includes(s);

/** Opened from inside Settings or a menu, with no button on the side. */
export const isInner = (s: SectionId | null) => s === "updates" || s === "about";

/** Looks, not places. */
export const TEXT_AND_INK = ["/layout/numbering", "/layout/text_size", "/layout/line_weight", "/ink"];

/** The section with the setting `id`. */
export function sectionOf(id: string): SectionId {
  if (TEXT_AND_INK.includes(id)) return "target";
  if (id === "/distance") return "grid";
  if (id === "/sheet/crop_marks") return "paper";
  const start = id.split("/")[1] ?? "";
  const places: Record<string, SectionId> = {
    layout: "layout",
    grid: "grid",
    sheet: "header",
    card: "card",
    paper: "paper",
    tile: "paper",
    export: "export",
    units: "units",
  };
  return places[start] ?? "target";
}

/** Every setting there is now, once. */
export function allFields(view: View): Field[] {
  const all = [
    ...view.options, ...(view.hand ? [view.hand.custom] : []), ...view.grid, ...view.sheet,
    ...view.card, ...view.paper, ...view.export, ...view.units,
  ];
  return all.filter((f, i) => all.findIndex((o) => o.id === f.id) === i);
}
