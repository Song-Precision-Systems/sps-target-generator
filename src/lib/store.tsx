import { listen } from "@tauri-apps/api/event";
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import { toast } from "sonner";
import { change, host, type Changes, type UpdateStatus, type View } from "./api";

type Pane = "target" | "presets" | "settings" | "updates" | "about";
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
  loadPreset: (name: string) => Promise<void>;
  /** What the right panel shows, and how many times it was asked for. */
  pane: Pane;
  paneCalls: number;
  showPane: (p: Pane) => void;
  /** Which side panel is open while the window is narrow. */
  side: Side | null;
  setSide: (s: Side | null) => void;
  update: Update;
  checkUpdate: () => void;
  installing: boolean;
  installUpdate: () => void;
  busy: boolean;
  /** "PDF", "PNG" or "SVG". */
  format: string;
  exportSheet: (calibration?: boolean) => void;
  print: (calibration?: boolean) => void;
}

const Context = createContext<App | null>(null);

/** The part of the app that never changes: using it alone never redraws. */
type Actions = Pick<App, "run" | "act" | "edit" | "loadPreset" | "showPane">;
const ActionsContext = createContext<Actions | null>(null);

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

const DAY = 24 * 60 * 60 * 1000;

export function AppProvider({ children }: { children: ReactNode }) {
  const [view, setView] = useState<View | null>(null);
  const [failed, setFailed] = useState("");
  const [{ pane, paneCalls }, setPane] = useState({ pane: "target" as Pane, paneCalls: 0 });
  const [side, setSide] = useState<Side | null>(null);
  const [update, setUpdate] = useState<Update>({ state: "checking" });
  const [installing, setInstalling] = useState(false);
  const [busy, setBusy] = useState(false);
  const sent = useRef(0);
  const shown = useRef(0);
  const checks = useRef(0);
  const working = useRef(false);

  const run = useCallback<App["run"]>(async (command, args) => {
    const n = ++sent.current;
    try {
      const next = await change(command, args);
      if (next.notice) toast.error(next.notice);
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
      if (error) toast.error(error);
      return !error;
    },
    [run],
  );

  const edit = useCallback((id: string, value: string) => act("edit", { id, value }), [act]);

  const showPane = useCallback((p: Pane) => {
    setPane((now) => ({ pane: p, paneCalls: now.paneCalls + 1 }));
    // Presets, settings, updates and about live in the right panel.
    if (p !== "target") setSide("right");
  }, []);

  const loadPreset = useCallback(
    async (name: string) => {
      if (await act("load_preset", { name })) showPane("target");
    },
    [act, showPane],
  );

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
    try {
      await host.installUpdate();
    } catch (e) {
      toast.error(String(e));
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
      toast.error(String(e));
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
    if (auto === undefined || installing) return;
    if (!auto) {
      checks.current++;
      setUpdate({ state: "off" });
      return;
    }
    void checkUpdate();
    const timer = setInterval(checkUpdate, DAY);
    return () => clearInterval(timer);
  }, [auto, channel, installing, checkUpdate]);

  const format =
    view?.export.find((f) => f.id === "/export/format")?.value.toUpperCase() ?? "";
  const app = useMemo<App | null>(
    () =>
      view && {
        view, run, act, edit, loadPreset, pane, paneCalls, showPane, side, setSide, update,
        checkUpdate, installing, installUpdate, busy, format, exportSheet, print,
      },
    [
      view, run, act, edit, loadPreset, pane, paneCalls, showPane, side, update, checkUpdate,
      installing, installUpdate, busy, format, exportSheet, print,
    ],
  );
  const actions = useMemo(
    () => ({ run, act, edit, loadPreset, showPane }),
    [run, act, edit, loadPreset, showPane],
  );
  if (failed) return <p className="p-6">The app could not start: {failed}</p>;
  return (
    app && (
      <ActionsContext value={actions}>
        <Context value={app}>{children}</Context>
      </ActionsContext>
    )
  );
}
