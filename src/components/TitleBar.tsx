import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { cn } from "cn";
import { Copy, Minus, SearchIcon, Square, X } from "lucide-react";
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { Button } from "@/components/ui/button";
import {
  Command, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList, CommandShortcut,
} from "@/components/ui/command";
import { Dialog, DialogContent, DialogDescription, DialogTitle, DialogTrigger } from "@/components/ui/dialog";
import { Kbd } from "@/components/ui/kbd";
import {
  Menubar, MenubarContent, MenubarItem, MenubarMenu, MenubarSeparator, MenubarShortcut, MenubarTrigger,
} from "@/components/ui/menubar";
import mark from "../assets/mark.svg";
import { host } from "../lib/api";
import { allFields, sectionOf, TITLES } from "../lib/sections";
import { complain, useApp } from "../lib/store";
import { useZoomMoves } from "../lib/zoom";

interface Action {
  name: string;
  keys?: string;
  off?: boolean;
  /** Its keys work without leaving the text box one is in. */
  stay?: boolean;
  go: () => void;
}
type MenuEntry = Action | "-";

/** Every command, once: the menus, the search box and the shortcuts share it. */
function useMenus(): [string, MenuEntry[]][] {
  const {
    view, act, edit, open, left, right, togglePanels, busy, exportSheet, print, checkUpdate,
  } = useApp();
  const panels = !!(left || right);
  const zoom = useZoomMoves();
  const { can_undo, can_redo, built_in, presets } = view;
  const { rulers } = view.app;
  const shows = (id: string) => view.sheet.find((f) => f.id === id)?.value === "true";
  const name = shows("/sheet/show_title");
  const distance = shows("/sheet/show_distance");
  const make = (): [string, MenuEntry[]][] => [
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
          stay: true,
          go: () => void act("history", { back: true }),
        },
        {
          name: "Redo",
          keys: "Ctrl+Y",
          off: !can_redo,
          stay: true,
          go: () => void act("history", { back: false }),
        },
      ],
    ],
    [
      "View",
      [
        { name: "Zoom In", keys: "Ctrl+=", stay: true, go: () => zoom.by(1.25) },
        { name: "Zoom Out", keys: "Ctrl+-", stay: true, go: () => zoom.by(0.8) },
        { name: "Actual Size", keys: "Ctrl+1", stay: true, go: () => zoom.to(1) },
        { name: "Fit Sheet", keys: "Ctrl+0", stay: true, go: zoom.fit },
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
          go: () => void act("load_preset", { name }),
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
        { name: "Visit Website", go: () => void host.openWebsite().catch(complain) },
        { name: "About", go: () => open("about") },
      ],
    ],
  ];
  // Only made again when something in it is different.
  return useMemo(make, [
    act, edit, open, panels, togglePanels, busy, exportSheet, print, checkUpdate, zoom, can_undo,
    can_redo, built_in, presets, rulers, name, distance,
  ]);
}

/** Keys the browser would use for itself: find, reload, caret browsing. */
const BROWSER_KEYS = ["F3", "F5", "F7"];

function useShortcuts(menus: [string, MenuEntry[]][], setSearch: (open: boolean) => void) {
  const latest = useRef({ menus, setSearch });
  latest.current = { menus, setSearch };
  useEffect(() => {
    const down = (e: KeyboardEvent) => {
      if (BROWSER_KEYS.includes(e.key)) e.preventDefault();
      if (e.key === "F10") {
        e.preventDefault();
        document.querySelector<HTMLElement>("[data-slot=menubar-trigger]")?.focus();
      }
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
      if (action || "kfgjoruw".includes(key) || (key === "a" && !input)) e.preventDefault();
      // An open menu or list has the keyboard until it closes.
      const lists = "[data-radix-popper-content-wrapper]:not(:has([data-slot=tooltip-content]))";
      if (document.querySelector(`${lists}, [data-slot=select-content]`)) return;
      if (key === "k") return latest.current.setSearch(true);
      if (!action || action === "-") return;
      latest.current.setSearch(false);
      if (!action.stay) input?.blur();
      if (!action.off) action.go();
    };
    addEventListener("keydown", down);
    return () => removeEventListener("keydown", down);
  }, []);
}

/** Everything that can be found. Only made while the search box is open. */
function SearchList({ menus, close }: { menus: [string, MenuEntry[]][]; close: () => void }) {
  const { view, edit, open, goTo } = useApp();
  const pick = (go: () => void) => () => {
    close();
    go();
  };
  return (
    <Command
      loop
      filter={(value, search) => (value.toLowerCase().includes(search.toLowerCase()) ? 1 : 0)}
      label="Search commands"
    >
      <CommandInput placeholder="Search" />
      <CommandList className="max-h-[50vh]">
        <CommandEmpty>No Matches</CommandEmpty>
        <CommandGroup heading="Target">
          {view.styles.map((s) => (
            <CommandItem
              key={s.key}
              value={`target ${s.label}`}
              onSelect={pick(() => (open("target"), void edit("/style", s.key)))}
            >
              {s.label}
            </CommandItem>
          ))}
        </CommandGroup>
        <CommandGroup heading="Settings">
          {allFields(view).map((f) => {
            const place = TITLES[sectionOf(f.id)];
            return (
              <CommandItem
                key={f.id}
                value={`setting ${place} ${f.label}`}
                onSelect={pick(() => goTo(f.id, true))}
              >
                {f.label}
                <CommandShortcut className="tracking-normal">{place}</CommandShortcut>
              </CommandItem>
            );
          })}
        </CommandGroup>
        {menus.map(([title, entries]) => (
          <CommandGroup key={title} heading={title}>
            {entries.map(
              (a) =>
                a !== "-" &&
                !a.off && (
                  <CommandItem key={a.name} value={`${title} ${a.name}`} onSelect={pick(a.go)}>
                    {a.name}
                    <CommandShortcut className="tracking-normal">{a.keys}</CommandShortcut>
                  </CommandItem>
                ),
            )}
          </CommandGroup>
        ))}
      </CommandList>
    </Command>
  );
}

function Search({ menus, open, setOpen }: {
  menus: [string, MenuEntry[]][];
  open: boolean;
  setOpen: (o: boolean) => void;
}) {
  /** What had the keyboard before. */
  const from = useRef<Element | null>(null);
  return (
    <Dialog open={open} onOpenChange={setOpen}>
      <DialogTrigger asChild>
        <Button
          variant="outline"
          aria-label="Search settings, commands and presets"
          className="w-full justify-start font-normal text-muted-foreground max-[899px]:justify-center max-[899px]:px-0"
        >
          <SearchIcon />
          <span className="flex-1 text-left max-[899px]:hidden">Search</span>
          <Kbd className="max-[899px]:hidden">Ctrl+K</Kbd>
        </Button>
      </DialogTrigger>
      <DialogContent
        showCloseButton={false}
        onOpenAutoFocus={() => (from.current = document.activeElement)}
        // A command that moved the focus keeps it.
        onCloseAutoFocus={(e) => {
          e.preventDefault();
          const moved = document.activeElement !== document.body;
          if (!moved && from.current instanceof HTMLElement) from.current.focus();
        }}
        className="top-1/5 translate-y-0 overflow-hidden rounded-xl! p-0"
      >
        <DialogTitle className="sr-only">Search</DialogTitle>
        <DialogDescription className="sr-only">Settings, commands and presets</DialogDescription>
        <SearchList menus={menus} close={() => setOpen(false)} />
      </DialogContent>
    </Dialog>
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
  const b = "h-full w-11 rounded-none";
  return (
    <div className="ml-1 flex h-full">
      <Button variant="ghost" aria-label="Minimize" className={b} onClick={() => void win.minimize()}>
        <Minus />
      </Button>
      <Button
        ref={button}
        variant="ghost"
        aria-label={max ? "Restore" : "Maximize"}
        className={cn(b, hover && "bg-muted/50")}
        onClick={() => void win.toggleMaximize()}
      >
        {max ? <Copy className="size-3! -scale-x-100" /> : <Square className="size-3!" />}
      </Button>
      <Button
        variant="ghost"
        aria-label="Close"
        className={cn(b, "hover:bg-primary! hover:text-primary-foreground")}
        onClick={() => void win.close()}
      >
        <X />
      </Button>
    </div>
  );
}

const Menus = memo(function Menus({ menus }: { menus: [string, MenuEntry[]][] }) {
  return (
    <Menubar className="h-7 shrink-0 gap-0 border-0 bg-transparent p-0" aria-label="Menu">
      {menus.map(([title, entries]) => (
        <MenubarMenu key={title}>
          <MenubarTrigger className="h-7 py-0 text-muted-foreground aria-expanded:text-foreground focus-visible:bg-muted">
            {title}
          </MenubarTrigger>
          <MenubarContent
            className="max-h-(--radix-menubar-content-available-height) min-w-52 overflow-y-auto"
            // A command that moved the focus keeps it.
            onCloseAutoFocus={(e) =>
              document.activeElement instanceof HTMLInputElement && e.preventDefault()
            }
          >
            {entries.map((a, i) =>
              a === "-" ? (
                <MenubarSeparator key={i} />
              ) : (
                <MenubarItem key={a.name} disabled={a.off} onSelect={a.go}>
                  {a.name}
                  {a.keys && <MenubarShortcut className="tracking-normal">{a.keys}</MenubarShortcut>}
                </MenubarItem>
              ),
            )}
          </MenubarContent>
        </MenubarMenu>
      ))}
    </Menubar>
  );
});

const drag = { "data-tauri-drag-region": true };

/** The window's own frame: menus on the left, search on the centre line, what
    comes out of it all and the window buttons on the right. */
export function TitleBar() {
  const { exportSheet, print, busy, format } = useApp();
  const [search, setSearch] = useState(false);
  const menus = useMenus();
  useShortcuts(menus, setSearch);
  return (
    <header
      {...drag}
      className="line-b centre-line h-9 shrink-0 bg-sidebar [--mid:28px] min-[900px]:[--mid:192px] min-[1280px]:[--mid:288px]"
    >
      <div {...drag} className="flex min-w-0 items-center gap-2 pl-3">
        <img src={mark} alt="" className="pointer-events-none size-5 shrink-0" />
        <span className="pointer-events-none shrink-0 font-display text-[0.6875rem] font-bold tracking-[0.18em] whitespace-nowrap uppercase max-[1279px]:hidden">
          Song Precision Systems
        </span>
        <Menus menus={menus} />
      </div>
      <Search menus={menus} open={search} setOpen={setSearch} />
      <div {...drag} className="flex h-full min-w-0 items-center justify-end gap-1">
        <Button variant="outline" onClick={() => print()} disabled={busy}>
          Print
        </Button>
        <Button onClick={() => exportSheet()} disabled={busy}>
          Export {format}
        </Button>
        <WindowButtons />
      </div>
    </header>
  );
}
