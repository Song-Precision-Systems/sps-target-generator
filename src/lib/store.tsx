import { listen } from "@tauri-apps/api/event";
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import { toast } from "sonner";
import { change, host, type Changes, type UpdateStatus, type View } from "./api";
import { still } from "./motion";
import { isInner, isLeft, sectionOf, TITLES, type Left, type Right, type SectionId } from "./sections";

/** Where a bar is unless they are swapped: then each is on the other side. */
export type Side = "left" | "right";
type Update =
  | UpdateStatus
  | { state: "checking" }
  | { state: "offline" }
  /** Automatic checks are turned off, and nobody has asked yet. */
  | { state: "off" };

interface App {
  view: View;
  /** Send a change. Resolves to an error message, or null when it worked. */
  run: <K extends keyof Changes>(command: K, args?: Changes[K]) => Promise<string | null>;
  /** The same, showing any error as a toast. */
  act: <K extends keyof Changes>(command: K, args?: Changes[K]) => Promise<boolean>;
  edit: (id: string, value: string) => Promise<boolean>;
  /** The section open on each side. */
  left: Left | null;
  right: Right | null;
  /** How many times Presets was asked for. */
  presetCalls: number;
  open: (s: SectionId) => void;
  close: (s: Side) => void;
  /** From an inner section to what was open before it, or else to Settings. */
  back: () => void;
  /** Hide both sides, or bring back what was there. */
  togglePanels: () => void;
  /** Open the section with this setting, and point it out. `focus` puts the
      keyboard on it too. */
  goTo: (id: string, focus?: boolean) => void;
  /** Panels lie over the sheet, one at a time. */
  narrow: boolean;
  update: Update;
  checkUpdate: () => void;
  installing: boolean;
  /** How much of the update is downloaded, in percent. */
  downloaded: number;
  installUpdate: () => void;
  busy: boolean;
  /** "PDF", "PNG" or "SVG". */
  format: string;
  exportSheet: (calibration?: boolean) => void;
  print: (calibration?: boolean) => void;
}

const Context = createContext<App | null>(null);

/** The part of the app that never changes: using it alone never redraws. */
type Actions = Pick<App, "run" | "act" | "edit" | "goTo">;
const ActionsContext = createContext<Actions | null>(null);

/** The setting to point out. `seen` once it has been. */
interface Spot {
  id: string;
  focus: boolean;
  seen: boolean;
}
const SpotContext = createContext<Spot | null>(null);

/** For the row of the setting `id`: it scrolls into view and lights up when
    someone clicks what it changes on the sheet. */
export function useSpot<T extends HTMLElement>(id?: string): RefObject<T | null> {
  const row = useRef<T>(null);
  const spot = useContext(SpotContext);
  useEffect(() => {
    if (!row.current || !spot || spot.seen || spot.id !== id) return;
    spot.seen = true;
    row.current.scrollIntoView({ block: "center", behavior: still() ? "auto" : "smooth" });
    const lit = { background: "var(--input)" };
    row.current.animate([lit, { ...lit, offset: 0.5 }, { background: "transparent" }], {
      duration: 1600,
      easing: "ease-out",
    });
    const control = row.current.querySelector<HTMLElement>("input, button:not([tabindex='-1'])");
    if (spot.focus) control?.focus({ preventScroll: true });
  }, [spot, id]);
  return row;
}

export function useActions() {
  const actions = useContext(ActionsContext);
  if (!actions) throw new Error("useActions needs AppProvider");
  return actions;
}

/** `next`, but made of the old pieces wherever they are equal, so only what
    really changed is drawn again. */
function keep<T>(old: T, next: T): T {
  if (Object.is(old, next)) return old;
  if (typeof old !== "object" || typeof next !== "object" || !old || !next) return next;
  if (Array.isArray(old) !== Array.isArray(next)) return next;
  const a = old as Record<string, unknown>;
  const b = next as Record<string, unknown>;
  const keys = Object.keys(b);
  let same = keys.length === Object.keys(a).length;
  for (const k of keys) {
    b[k] = keep(a[k], b[k]);
    same &&= Object.is(a[k], b[k]);
  }
  return same ? old : next;
}

export function useApp() {
  const app = useContext(Context);
  if (!app) throw new Error("useApp needs AppProvider");
  return app;
}

/** An error stays long enough to be read. */
export const complain = (error: unknown) => toast.error(String(error), { duration: 10_000 });

/** Asked for before anything is drawn, so that the window opens sooner. */
const first = change("view");

const DAY = 24 * 60 * 60 * 1000;
const NARROW = "(width < 1100px)";

interface Open {
  left: Left | null;
  right: Right | null;
}
const OPEN: Open = { left: "target", right: null };
const NONE: Open = { left: null, right: null };
const MEMORY = "panels";

/** The sections that were open last time. */
function remembered(): Open {
  try {
    const { left, right } = JSON.parse(localStorage.getItem(MEMORY) ?? "") as Open;
    const known = (s: string | null) => s === null || s in TITLES;
    if (known(left) && known(right)) return { left, right };
  } catch {
    // Nothing saved yet.
  }
  return OPEN;
}

function useNarrow() {
  const [narrow, set] = useState(() => matchMedia(NARROW).matches);
  useEffect(() => {
    const m = matchMedia(NARROW);
    const go = () => set(m.matches);
    m.addEventListener("change", go);
    return () => m.removeEventListener("change", go);
  }, []);
  return narrow;
}

export function AppProvider({ children }: { children: ReactNode }) {
  const [view, setView] = useState<View | null>(null);
  const [failed, setFailed] = useState("");
  const narrow = useNarrow();
  const [wide, setWide] = useState(remembered);
  const [over, setOver] = useState(NONE);
  const [presetCalls, setPresetCalls] = useState(0);
  /** What Back returns to, the last one first, and what is open now. */
  const past = useRef<SectionId[]>([]);
  const here = useRef<SectionId | null>(null);
  const [spot, setSpot] = useState<Spot | null>(null);
  const [update, setUpdate] = useState<Update>({ state: "checking" });
  const [installing, setInstalling] = useState(false);
  const [downloaded, setDownloaded] = useState(0);
  const [busy, setBusy] = useState(false);
  const sent = useRef(0);
  const shown = useRef(0);
  const checks = useRef(0);
  const working = useRef(false);
  const downloading = useRef(false);

  const run = useCallback<App["run"]>(async (command, args) => {
    const n = ++sent.current;
    try {
      const next = await (command === "view" ? first : change(command, args));
      if (next.notice) complain(next.notice);
      // Quick typing can overlap; an older answer never replaces a newer one.
      if (n > shown.current) {
        shown.current = n;
        // Always a new view, even when nothing in it is new.
        setView((old) => (old ? { ...keep(old, next) } : next));
      }
      return null;
    } catch (e) {
      return String(e);
    }
  }, []);

  const act = useCallback<App["act"]>(
    async (command, args) => {
      const error = await run(command, args);
      if (error) complain(error);
      return !error;
    },
    [run],
  );

  const edit = useCallback((id: string, value: string) => act("edit", { id, value }), [act]);

  const open = useCallback(
    (s: SectionId) => {
      const now = here.current;
      if (!isInner(s)) {
        // One on the other side leaves this one open, if there is room.
        if (narrow || !isLeft(s)) past.current = [];
      } else if (now !== s) past.current = now ? [now, ...past.current] : [];
      const part = isLeft(s) ? { left: s } : { right: s };
      if (narrow) setOver({ ...NONE, ...part });
      else setWide((now) => ({ ...now, ...part }));
      if (s === "presets") setPresetCalls((n) => n + 1);
    },
    [narrow],
  );
  const close = useCallback(
    (s: Side) => {
      // The keyboard goes back to the button that opened it.
      const on = document.activeElement;
      if (on?.matches(`aside[data-side=${s}] :focus-visible`)) {
        document.querySelector<HTMLElement>(`nav[data-side=${s}] [data-state=on]`)?.focus();
      }
      (narrow ? setOver : setWide)((now) => (now[s] ? { ...now, [s]: null } : now));
    },
    [narrow],
  );
  const back = useCallback(() => {
    const [to = "settings", ...rest] = past.current;
    // The button goes away with the section, so the keyboard moves on.
    if (document.activeElement?.matches("aside :focus-visible")) {
      document.querySelector<HTMLElement>("nav[data-side=right] [data-state=on]")?.focus();
    }
    here.current = null;
    open(to);
    past.current = rest;
  }, [open]);
  /** What was open before both sides were hidden. */
  const hidden = useRef(OPEN);
  const togglePanels = useCallback(() => {
    const [now, set] = narrow ? [over, setOver] : [wide, setWide];
    const was = hidden.current;
    if (now.left || now.right) {
      hidden.current = now;
      set(NONE);
    } else set(narrow && was.left ? { ...NONE, left: was.left } : was);
  }, [narrow, over, wide]);
  const goTo = useCallback(
    (id: string, focus = false) => {
      open(sectionOf(id));
      setSpot({ id, focus, seen: false });
    },
    [open],
  );
  useEffect(() => localStorage.setItem(MEMORY, JSON.stringify(wide)), [wide]);
  useEffect(() => setOver(NONE), [narrow]);
  const { left, right } = narrow ? over : wide;
  useEffect(() => {
    here.current = right ?? (narrow ? left : null);
  }, [left, right, narrow]);

  const checkUpdate = useCallback(async () => {
    const n = ++checks.current;
    const answer = (u: Update) => n === checks.current && setUpdate(u);
    answer({ state: "checking" });
    try {
      answer(await host.checkUpdate());
    } catch {
      answer({ state: "offline" });
    }
  }, []);

  const installUpdate = useCallback(async () => {
    setInstalling(true);
    setDownloaded(0);
    downloading.current = true;
    try {
      await host.installUpdate(setDownloaded);
    } catch (e) {
      complain(e);
      downloading.current = false;
      setInstalling(false);
    }
  }, []);

  /** One export or print at a time. */
  const once = useCallback(async (job: () => Promise<void>) => {
    if (working.current) return;
    working.current = true;
    setBusy(true);
    try {
      await job();
    } catch (e) {
      complain(e);
    } finally {
      working.current = false;
      setBusy(false);
    }
  }, []);

  const exportSheet = useCallback(
    (calibration = false) =>
      void once(async () => {
        const saved = await host.exportSheet(calibration);
        if (!saved) return;
        const more = saved.files > 1 ? ` and ${saved.files - 1} more` : "";
        toast(`Saved to ${saved.path}${more}`);
      }),
    [once],
  );
  const print = useCallback(
    (calibration = false) =>
      void once(async () => {
        const how = await host.print(calibration);
        if (how === "sent") toast("Sent to the printer at 100%");
        if (how === "opened") toast("Opened to print. Choose 100% or Actual Size.");
      }),
    [once],
  );

  useEffect(() => {
    void run("view").then((e) => e && setFailed(e));
    const off = listen("still-working", () =>
      toast("Still exporting or printing. Close the app when that is done."),
    );
    return () => void off.then((f) => f());
  }, [run]);

  const auto = view?.app.auto_check;
  const channel = view?.app.channel;
  useEffect(() => {
    if (auto === undefined) return;
    if (!auto) {
      checks.current++;
      setUpdate({ state: "off" });
      return;
    }
    void checkUpdate();
    // A download in progress is left alone.
    const timer = setInterval(() => downloading.current || void checkUpdate(), DAY);
    return () => clearInterval(timer);
  }, [auto, channel, checkUpdate]);

  const format =
    view?.export.find((f) => f.id === "/export/format")?.value.toUpperCase() ?? "";
  const app = useMemo<App | null>(
    () =>
      view && {
        view, run, act, edit, left, right, presetCalls, open, close, back, togglePanels, goTo, narrow, update,
        checkUpdate, installing, downloaded, installUpdate, busy, format, exportSheet, print,
      },
    [
      view, run, act, edit, left, right, presetCalls, open, close, back, togglePanels, goTo, narrow, update,
      checkUpdate, installing, downloaded, installUpdate, busy, format, exportSheet, print,
    ],
  );
  const actions = useMemo(() => ({ run, act, edit, goTo }), [run, act, edit, goTo]);
  if (failed) return <p className="p-6">The app could not start: {failed}</p>;
  return (
    app && (
      <ActionsContext value={actions}>
        <SpotContext value={spot}>
          <Context value={app}>{children}</Context>
        </SpotContext>
      </ActionsContext>
    )
  );
}
