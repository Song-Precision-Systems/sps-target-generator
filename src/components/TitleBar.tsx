import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Command } from "cmdk";
import { Copy, Minus, Square, X } from "lucide-react";
import { Menubar } from "radix-ui";
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { flushSync } from "react-dom";
import { toast } from "sonner";
import mark from "../assets/mark.svg";
import { host } from "../lib/api";
import { cn } from "../lib/cn";
import { allFields, sectionOf, TITLES } from "../lib/sections";
import { useApp } from "../lib/store";
import { useZoomMoves } from "../lib/zoom";
import { Button } from "./ui";

interface Action {
  name: string;
  keys?: string;
  off?: boolean;
  go: () => void;
}
type Entry = Action | "-";

/** Every command, once: the menus, the search box and the shortcuts share it. */
function useMenus(): [string, Entry[]][] {
  const {
    view, act, edit, loadPreset, open, left, right, togglePanels, busy, exportSheet, print, checkUpdate,
  } = useApp();
  const panels = !!(left || right);
  const zoom = useZoomMoves();
  const { can_undo, can_redo, built_in, presets } = view;
  const { rulers } = view.app;
  const shows = (id: string) => view.sheet.find((f) => f.id === id)?.value === "true";
  const name = shows("/sheet/show_title");
  const distance = shows("/sheet/show_distance");
  const make = (): [string, Entry[]][] => [
    [
      "File",
      [
        { name: "New Target", keys: "Ctrl+N", go: () => void act("new_target") },
        { name: "Save as Preset", keys: "Ctrl+S", go: () => open("presets") },
        "-",
        { name: "Export", keys: "Ctrl+E", off: busy, go: () => exportSheet() },
        { name: "Print", keys: "Ctrl+P", off: busy, go: () => print() },
        "-",
        { name: "Settings", keys: "Ctrl+,", go: () => open("settings") },
        { name: "Exit", go: () => void getCurrentWindow().close() },
      ],
    ],
    [
      "Edit",
      [
        {
          name: "Undo",
          keys: "Ctrl+Z",
          off: !can_undo,
          go: () => void act("history", { back: true }),
        },
        {
          name: "Redo",
          keys: "Ctrl+Y",
          off: !can_redo,
          go: () => void act("history", { back: false }),
        },
      ],
    ],
    [
      "View",
      [
        { name: "Zoom In", keys: "Ctrl+=", go: () => zoom.by(1.25) },
        { name: "Zoom Out", keys: "Ctrl+-", go: () => zoom.by(0.8) },
        { name: "Actual Size", keys: "Ctrl+1", go: () => zoom.to(1) },
        { name: "Fit Sheet", keys: "Ctrl+0", go: zoom.fit },
        "-",
        { name: panels ? "Hide Panels" : "Show Panels", keys: "Ctrl+B", go: togglePanels },
        {
          name: rulers ? "Hide Rulers" : "Show Rulers",
          go: () => void act("app_setting", { key: "rulers", value: String(!rulers) }),
        },
        "-",
        {
          name: name ? "Hide Title" : "Show Title",
          go: () => void edit("/sheet/show_title", String(!name)),
        },
        {
          name: distance ? "Hide Distance" : "Show Distance",
          go: () => void edit("/sheet/show_distance", String(!distance)),
        },
      ],
    ],
    [
      "Presets",
      [
        ...[...built_in, ...presets].map((name) => ({
          name,
          go: () => void loadPreset(name),
        })),
        "-",
        { name: "Manage Presets", go: () => open("presets") },
      ],
    ],
    [
      "Help",
      [
        { name: "Export Calibration Sheet", off: busy, go: () => exportSheet(true) },
        { name: "Print Calibration Sheet", off: busy, go: () => print(true) },
        "-",
        { name: "Check for Updates", go: () => (open("updates"), checkUpdate()) },
        { name: "Visit Website", go: () => void host.openWebsite().catch((e) => toast.error(String(e))) },
        { name: "About", go: () => open("about") },
      ],
    ],
  ];
  // Only made again when something in it is different.
  return useMemo(make, [
    act, edit, loadPreset, open, panels, togglePanels, busy, exportSheet, print, checkUpdate, zoom,
    can_undo, can_redo, built_in, presets, rulers, name, distance,
  ]);
}

/** Keys the browser would use for itself: find, reload, caret browsing. */
const BROWSER_KEYS = ["F3", "F5", "F7"];

function useShortcuts(menus: [string, Entry[]][], setSearch: (open: boolean) => void) {
  const latest = useRef({ menus, setSearch });
  latest.current = { menus, setSearch };
  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (BROWSER_KEYS.includes(e.key)) e.preventDefault();
      if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
      const key = e.key === "+" ? "=" : e.key.toLowerCase();
      const input = e.target instanceof HTMLInputElement ? e.target : null;
      // Half-typed text has its own undo.
      if (input && input.dataset.setting !== "settled" && "zy".includes(key)) return;
      const keys = key === "z" && e.shiftKey ? "Ctrl+Y" : `Ctrl+${key.toUpperCase()}`;
      const action = latest.current.menus
        .flatMap(([, entries]) => entries)
        .find((a) => a !== "-" && a.keys === keys);
      // The browser's own reload, find and so on have no place here.
      if (action || "kfgjoruw".includes(key)) e.preventDefault();
      // An open menu or list has the keyboard until it closes.
      if (document.querySelector("[data-radix-popper-content-wrapper]")) return;
      if (key === "k") return latest.current.setSearch(true);
      if (!action || action === "-") return;
      latest.current.setSearch(false);
      input?.blur();
      if (!action.off) action.go();
    };
    addEventListener("keydown", down);
    return () => removeEventListener("keydown", down);
  }, []);
}

function Search({ menus, open, setOpen }: {
  menus: [string, Entry[]][];
  open: boolean;
  setOpen: (o: boolean) => void;
}) {
  const { view, edit, open: show, goTo } = useApp();
  const box = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const code = `${view.title}, ${view.distance}`.toUpperCase();
  const pick = (go: () => void) => () => {
    setOpen(false);
    go();
  };
  const item =
    "flex items-center justify-between gap-4 rounded-[4px] px-2.5 py-1.5 text-[13px] data-[selected=true]:bg-bone data-[selected=true]:text-ink";
  const group =
    "[&_[cmdk-group-heading]]:px-2.5 [&_[cmdk-group-heading]]:pt-2 [&_[cmdk-group-heading]]:pb-1 [&_[cmdk-group-heading]]:text-xs [&_[cmdk-group-heading]]:text-mute";
  return (
    <div
      ref={box}
      onBlur={(e) => {
        // Also when a click lands on something that takes no focus.
        if (open && !box.current?.contains(e.relatedTarget)) setOpen(false);
      }}
      className={cn(
        "relative h-8 w-[300px] min-w-28",
        !open && "max-[900px]:hidden",
      )}
    >
      {open ? (
        <Command
          loop
          filter={(value, search) => (value.toLowerCase().includes(search.toLowerCase()) ? 1 : 0)}
          label="Search commands"
          onKeyDown={(e) => {
            if (e.key !== "Escape") return;
            e.stopPropagation();
            flushSync(() => setOpen(false));
            button.current?.focus();
          }}
        >
          <Command.Input
            autoFocus
            placeholder="Search"
            className="h-8 w-full border border-edge bg-raised px-3 font-mono text-xs placeholder:text-mute focus-visible:outline-none"
          />
          <Command.List
            // Keep the typing focus, so pressing a choice doesn't close the list.
            onMouseDown={(e) => e.preventDefault()}
            className="absolute top-9 right-0 z-50 max-h-[60vh] w-[340px] overflow-auto rounded-[6px] border border-edge bg-raised p-1"
          >
            <Command.Empty className="px-2.5 py-3 text-[13px] text-dim">No Matches</Command.Empty>
            <Command.Group heading="Target" className={group}>
              {view.styles.map((s) => (
                <Command.Item
                  key={s.key}
                  value={`target ${s.label}`}
                  onSelect={pick(() => (show("target"), void edit("/style", s.key)))}
                  className={item}
                >
                  {s.label}
                </Command.Item>
              ))}
            </Command.Group>
            <Command.Group heading="Settings" className={group}>
              {allFields(view).map((f) => {
                const place = TITLES[sectionOf(f.id)];
                return (
                  <Command.Item
                    key={f.id}
                    value={`setting ${place} ${f.label}`}
                    onSelect={pick(() => goTo(f.id))}
                    className={item}
                  >
                    {f.label}
                    <span className="text-xs opacity-70">{place}</span>
                  </Command.Item>
                );
              })}
            </Command.Group>
            {menus.map(([title, entries]) => (
              <Command.Group key={title} heading={title} className={group}>
                {entries.map(
                  (a) =>
                    a !== "-" &&
                    !a.off && (
                      <Command.Item
                        key={a.name}
                        value={`${title} ${a.name}`}
                        onSelect={pick(a.go)}
                        className={item}
                      >
                        {a.name}
                        <span className="font-mono text-xs opacity-70">{a.keys}</span>
                      </Command.Item>
                    ),
                )}
              </Command.Group>
            ))}
          </Command.List>
        </Command>
      ) : (
        <button
          ref={button}
          type="button"
          aria-label="Search settings, commands and presets"
          title="Ctrl+K"
          onClick={() => setOpen(true)}
          className="h-8 w-full truncate border border-line px-3 text-left font-mono text-xs text-fg transition-colors duration-150 hover:border-edge"
        >
          {code}
        </button>
      )}
    </div>
  );
}

/** Runs a callback with the element's box now, when it moves, and when the
    window goes to a screen with another scale. */
function useBox(ref: React.RefObject<HTMLElement | null>, f: (r: DOMRect) => void) {
  const call = useRef(f);
  call.current = f;
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const go = () => call.current(el.getBoundingClientRect());
    const watch = new ResizeObserver(go);
    watch.observe(el);
    watch.observe(document.body);
    let scale: MediaQueryList | null = null;
    const rescaled = () => {
      scale = matchMedia(`(resolution: ${devicePixelRatio}dppx)`);
      scale.addEventListener("change", rescaled, { once: true });
      go();
    };
    rescaled();
    return () => {
      watch.disconnect();
      scale?.removeEventListener("change", rescaled);
    };
  }, [ref]);
}

function WindowButtons() {
  const [max, setMax] = useState(false);
  const [hover, setHover] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const win = useMemo(() => getCurrentWindow(), []);
  useBox(button, (r) => {
    void host.placeMaximize(r);
    void win.isMaximized().then(setMax);
  });
  useEffect(() => {
    const off = listen<boolean>("maximize-hover", (e) => setHover(e.payload));
    return () => void off.then((f) => f());
  }, []);
  const b =
    "grid h-full w-[46px] place-items-center text-fg transition-colors duration-100 focus-visible:-outline-offset-2";
  return (
    <div className="flex h-full border-l border-line">
      <button type="button" aria-label="Minimize" className={cn(b, "hover:bg-raised")} onClick={() => void win.minimize()}>
        <Minus size={16} strokeWidth={1.5} />
      </button>
      <button
        ref={button}
        type="button"
        aria-label={max ? "Restore" : "Maximize"}
        className={cn(b, "hover:bg-raised", hover && "bg-raised")}
        onClick={() => void win.toggleMaximize()}
      >
        {max ? (
          <Copy size={14} strokeWidth={1.5} className="-scale-x-100" />
        ) : (
          <Square size={12} strokeWidth={1.5} />
        )}
      </button>
      <button type="button" aria-label="Close" className={cn(b, "hover:bg-bone hover:text-ink")} onClick={() => void win.close()}>
        <X size={16} strokeWidth={1.5} />
      </button>
    </div>
  );
}

const Menus = memo(function Menus({ menus }: { menus: [string, Entry[]][] }) {
  return (
    <Menubar.Root className="flex shrink-0 items-center" aria-label="Menu">
      {menus.map(([title, entries]) => (
        <Menubar.Menu key={title}>
          <Menubar.Trigger className="rounded-[4px] px-2.5 py-1.5 text-xs tracking-[0.06em] text-dim uppercase transition-colors duration-150 hover:text-fg data-[state=open]:bg-raised data-[state=open]:text-fg">
            {title}
          </Menubar.Trigger>
          <Menubar.Portal>
            <Menubar.Content
              align="start"
              sideOffset={6}
              // A command that moved the focus keeps it.
              onCloseAutoFocus={(e) =>
                document.activeElement instanceof HTMLInputElement && e.preventDefault()
              }
              className="z-50 min-w-52 rounded-[6px] border border-edge bg-raised p-1"
            >
              {entries.map((a, i) =>
                a === "-" ? (
                  <Menubar.Separator key={i} className="mx-1 my-1 h-px bg-line" />
                ) : (
                  <Menubar.Item
                    key={a.name}
                    disabled={a.off}
                    onSelect={a.go}
                    className="flex items-center justify-between gap-6 rounded-[4px] px-2.5 py-1.5 text-[13px] outline-none data-disabled:text-mute data-highlighted:bg-bone data-highlighted:text-ink"
                  >
                    {a.name}
                    <span className="font-mono text-xs opacity-70">{a.keys}</span>
                  </Menubar.Item>
                ),
              )}
            </Menubar.Content>
          </Menubar.Portal>
        </Menubar.Menu>
      ))}
    </Menubar.Root>
  );
});

export function TitleBar() {
  const { exportSheet, print, busy, format } = useApp();
  const [search, setSearch] = useState(false);
  const menus = useMenus();
  useShortcuts(menus, setSearch);
  return (
    <header
      data-tauri-drag-region
      className="flex line-below h-12 shrink-0 items-center gap-3 bg-bg pl-4"
    >
      <img src={mark} alt="" className="pointer-events-none size-6 shrink-0" />
      <span className="pointer-events-none shrink-0 font-display text-sm font-bold tracking-[0.18em] whitespace-nowrap uppercase max-[1160px]:hidden">
        Song Precision Systems
      </span>
      <Menus menus={menus} />
      <div data-tauri-drag-region className="h-full flex-1" />
      <Search menus={menus} open={search} setOpen={setSearch} />
      <Button onClick={() => print()} disabled={busy} className={cn("h-8 shrink-0", search && "max-[900px]:hidden")}>
        Print
      </Button>
      <Button primary onClick={() => exportSheet()} disabled={busy} className="h-8 shrink-0 whitespace-nowrap">
        Export {format}
      </Button>
      <WindowButtons />
    </header>
  );
}
