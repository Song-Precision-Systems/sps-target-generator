import { listen } from "@tauri-apps/api/event";
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import { toast } from "sonner";
import { change, host, type Changes, type UpdateStatus, type View } from "./api";
import { still } from "./motion";
import { isInner, isLeft, sectionOf, TITLES, type Left, type Right, type SectionId } from "./sections";

export type Side = "left" | "right";
type Update =
  | UpdateStatus
  | { state: "checking" }
  | { state: "offline" }
  | { state: "off" };

interface App {
  view: View;
  run: <K extends keyof Changes>(command: K, args?: Changes[K]) => Promise<string | null>;
  act: <K extends keyof Changes>(command: K, args?: Changes[K]) => Promise<boolean>;
  edit: (id: string, value: string) => Promise<boolean>;
  left: Left | null;
  right: Right | null;
  presetCalls: number;
  open: (s: SectionId) => void;
  close: (s: Side) => void;
  back: () => void;
  togglePanels: () => void;
  goTo: (id: string, focus?: boolean) => void;
  narrow: boolean;
  update: Update;
  checkUpdate: () => void;
  installing: boolean;
  downloaded: number;
  installUpdate: () => void;
  busy: boolean;
  format: string;
  exportSheet: (calibration?: boolean) => void;
  print: (calibration?: boolean) => void;
}

const Context = createContext<App | null>(null);

type Actions = Pick<App, "run" | "act" | "edit" | "goTo">;
const ActionsContext = createContext<Actions | null>(null);

interface Spot {
  id: string;
  focus: boolean;
  seen: boolean;
}
const SpotContext = createContext<Spot | null>(null);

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

export const complain = (error: unknown) => toast.error(String(error), { duration: 10_000 });

const first = change("view");

const DAY = 24 * 60 * 60 * 1000;
const NARROW = "(width < 1100px)";

interface Open {
  left: Left | null;
  right: Right | null;
}
const OPEN: Open = { left: "target", right: null };
const NONE: Open = { left: null, right: null };

function panels({ left_panel: left, right_panel: right }: View["app"]): Open {
  const known = (s: string | null) => s === null || s in TITLES;
  return known(left) && known(right) ? ({ left, right } as Open) : OPEN;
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
  const [wide, setWide] = useState(OPEN);
  const [over, setOver] = useState(NONE);
  const [presetCalls, setPresetCalls] = useState(0);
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
      if (command === "view") setWide(panels(next.app));
      if (n > shown.current) {
        shown.current = n;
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
    if (document.activeElement?.matches("aside :focus-visible")) {
      document.querySelector<HTMLElement>("nav[data-side=right] [data-state=on]")?.focus();
    }
    here.current = null;
    open(to);
    past.current = rest;
  }, [open]);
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
  const ready = view !== null;
  useEffect(() => {
    if (ready) void host.keepPanels(wide.left, wide.right).catch(complain);
  }, [ready, wide]);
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
