import { Channel, invoke } from "@tauri-apps/api/core";

export type LengthUnit = "in" | "cm" | "mm";

/** A slider, counted in whole steps. The core knows what a step is. */
export interface Slide {
  min: number;
  max: number;
  /** Between two steps for a typed value that is not on one. */
  at: number;
}

export interface Field {
  id: string;
  label: string;
  kind: "text" | "toggle" | "choice" | "color";
  value: string;
  /** What an empty box stands for, if it may be empty. */
  empty: string;
  nudge: boolean;
  options: [string, string][];
  /** What it does, for the info icon. */
  help: string;
  slide: Slide | null;
}

export interface CardRow {
  index: number;
  key: string;
  label: string;
  on: boolean;
  value: string;
  reloading: boolean;
  help: string;
}

export interface View {
  version: string;
  style: string;
  title: string;
  styles: { key: string; label: string; summary: string; help: string }[];
  units: Field[];
  grid: Field[];
  paper: Field[];
  options: Field[];
  sheet: Field[];
  card: Field[];
  export: Field[];
  card_fields: CardRow[];
  /** The sheet on show, which one it is (from 0), and how many there are. */
  svg: string;
  page: number;
  pages: number;
  /** In inches. */
  paper_size: [number, number];
  /** Left, top, right and bottom of the grid, in inches. */
  grid_box: [number, number, number, number];
  length_unit: LengthUnit;
  render_ms: number;
  square: [string, string];
  /** The same for the small squares inside, if there are any. */
  small_square: [string, string] | null;
  /** Squares across the grid, and down. */
  squares: [number, number];
  /** How many across would fill the grid exactly, and the size they would be. */
  fits: [number, string][];
  /** What on this sheet belongs to which setting. Each box is its left, top,
      right and bottom, in inches. */
  parts: { id: string; label: string; boxes: [number, number, number, number][] }[];
  distance: string;
  summary: string;
  /** Said when a typed number of targets does not fit. */
  short: string | null;
  /** Placing targets one by one, for styles that can. `total` is 0 when off. */
  hand: { custom: Field; picked: number; total: number; fields: Field[] } | null;
  /** Left, top, right and bottom of each target on this sheet, in inches.
      Empty if they can't be placed one by one. */
  covers: ([number, number, number, number] | null)[];
  /** The size in the converter, and the same in every unit. */
  converter: [string, { label: string; value: string; help: string }[]];
  angle_squares: string[];
  can_undo: boolean;
  can_redo: boolean;
  presets: string[];
  built_in: string[];
  app: { auto_check: boolean; channel: "stable" | "beta"; rulers: boolean; swap_bars: boolean };
  notice: string | null;
}

export type UpdateStatus =
  | { state: "unset" }
  | { state: "latest" }
  | { state: "ready"; version: string; notes: string };

/** Commands that change something and answer with the new view. */
export interface Changes {
  view: undefined;
  /** `visit` marks one stay in a text box, which undoes as one step. */
  edit: { id: string; value: string; visit?: number };
  cancel_typing: { visit: number };
  nudge: { id: string; steps: number };
  /** `visit` is one drag, which undoes as one step. */
  slide: { id: string; to: number; visit: number };
  pick_target: { target: number };
  /** Squares that fill the width of the grid `across` times. */
  fit_grid: { across: number };
  convert: { text: string };
  add_target: undefined;
  remove_target: undefined;
  /** To one target, which is first taken out of its rows and columns. */
  change_target: { target: number; act: "edit" | "duplicate" | "center" | "delete" };
  reorder: { from: string; to: string };
  history: { back: boolean };
  show_page: { page: number };
  new_target: undefined;
  reset: undefined;
  load_preset: { name: string };
  save_preset: { name: string };
  copy_preset: { name: string };
  rename_preset: { from: string; to: string };
  delete_preset: { name: string };
  app_setting: { key: string; value: string };
}

export const change = <K extends keyof Changes>(command: K, args?: Changes[K]) =>
  invoke<View>(command, args);

export const host = {
  ready: () => invoke<void>("ready"),
  openWebsite: () => invoke<void>("open_website"),
  exportSheet: (calibration: boolean) =>
    invoke<{ path: string; files: number } | null>("export", { calibration }),
  print: (calibration: boolean) =>
    invoke<"sent" | "opened" | "cancelled">("print", { calibration }),
  screenPpi: () => invoke<number>("screen_ppi"),
  placeMaximize: (r: DOMRect) =>
    invoke<void>("place_maximize", { x: r.x, y: r.y, w: r.width, h: r.height }),
  checkUpdate: () => invoke<UpdateStatus>("check_update"),
  /** `onProgress` gets how much is downloaded, in percent. */
  installUpdate: (onProgress: (percent: number) => void) =>
    invoke<void>("install_update", { progress: new Channel<number>(onProgress) }),
};
