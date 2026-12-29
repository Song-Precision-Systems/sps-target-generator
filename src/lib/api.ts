import { Channel, invoke } from "@tauri-apps/api/core";

export type LengthUnit = "in" | "cm" | "mm";

export interface Slide {
  min: number;
  max: number;
  at: number;
  sheets: boolean;
}

export interface Field {
  id: string;
  label: string;
  kind: "text" | "toggle" | "choice" | "color";
  value: string;
  empty: string;
  nudge: boolean;
  options: [string, string][];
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
  styles: { key: string; label: string; help: string }[];
  units: Field[];
  grid: Field[];
  paper: Field[];
  options: Field[];
  sheet: Field[];
  card: Field[];
  export: Field[];
  card_fields: CardRow[];
  svg: string;
  page: number;
  pages: number;
  tiles: { across: number; down: number; sheets: [number, number, number, number][] } | null;
  paper_size: [number, number];
  grid_box: [number, number, number, number];
  length_unit: LengthUnit;
  square: [string, string];
  small_square: [string, string] | null;
  squares: [number, number];
  fits: [number, string][];
  parts: { id: string; label: string; boxes: [number, number, number, number][] }[];
  distance: string;
  short: string | null;
  hand: { custom: Field; picked: number; total: number; fields: Field[]; middle: Field[] } | null;
  covers: ([number, number, number, number] | null)[];
  converter: [string, { label: string; value: string; help: string }[]];
  angle_squares: string[];
  can_undo: boolean;
  can_redo: boolean;
  presets: string[];
  built_in: string[];
  app: {
    auto_check: boolean;
    channel: "stable" | "beta";
    rulers: boolean;
    swap_bars: boolean;
    light_mode: boolean;
    left_panel: string | null;
    right_panel: string | null;
  };
  notice: string | null;
}

export type UpdateStatus =
  | { state: "unset" }
  | { state: "latest" }
  | { state: "ready"; version: string; notes: string };

export interface Changes {
  view: undefined;
  edit: { id: string; value: string; visit?: number };
  cancel_typing: { visit: number };
  nudge: { id: string; steps: number };
  slide: { id: string; to: number; visit: number };
  pick_target: { target: number };
  fit_grid: { across: number };
  convert: { text: string };
  add_target: undefined;
  remove_target: undefined;
  change_target: { target: number; act: "edit" | "duplicate" | "center" | "delete" };
  reorder: { from: string; to: string };
  history: { back: boolean };
  show_page: { page: number | null };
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
  keepPanels: (left: string | null, right: string | null) =>
    invoke<void>("keep_panels", { left, right }),
  openWebsite: () => invoke<void>("open_website"),
  exportSheet: (calibration: boolean) =>
    invoke<{ path: string; files: number } | null>("export", { calibration }),
  print: (calibration: boolean) =>
    invoke<"sent" | "opened" | "cancelled">("print", { calibration }),
  screenPpi: () => invoke<number>("screen_ppi"),
  placeMaximize: (r: DOMRect) =>
    invoke<void>("place_maximize", { x: r.x, y: r.y, w: r.width, h: r.height }),
  checkUpdate: () => invoke<UpdateStatus>("check_update"),
  installUpdate: (onProgress: (percent: number) => void) =>
    invoke<void>("install_update", { progress: new Channel<number>(onProgress) }),
};
