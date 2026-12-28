import { cn } from "cn";
import {
  ChevronLeft, ChevronRight, createLucideIcon, Maximize, Minus, Plus, Redo2, Ruler as RulerIcon, Undo2,
} from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { RefObject } from "react";
import { Button } from "@/components/ui/button";
import {
  ContextMenu, ContextMenuContent, ContextMenuItem, ContextMenuSeparator, ContextMenuTrigger,
} from "@/components/ui/context-menu";
import {
  DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuSeparator, DropdownMenuShortcut,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { host, type Changes, type LengthUnit, type View } from "../lib/api";
import { fadeIn, glide, still } from "../lib/motion";
import { useApp } from "../lib/store";
import { clampZoom, useZoom } from "../lib/zoom";
import { IconButton } from "./Controls";

const RULER = 18;
/** Kept free around the sheet and its rulers. */
const EDGE = 28;
const PER_INCH = { in: 1, cm: 2.54, mm: 25.4 };

/** Ruler ticks in the chosen unit, thinned out so labels never collide. `size`
    is the sheet's in whole pixels, and every tick is on one. */
const Ruler = memo(function Ruler({ length, size, unit, from, to, down }: {
  length: number;
  size: number;
  unit: LengthUnit;
  /** Both edges of the grid, in inches. */
  from: number;
  to: number;
  down?: boolean;
}) {
  const scale = size / length;
  const ticks = useMemo(() => {
    const px = scale / PER_INCH[unit];
    const numbers = [1, 2, 5, 10, 20, 50, 100, 200].find((n) => n * px >= 26) ?? 500;
    const parts = unit === "in" ? [10, 4, 2, 1] : [10, 5, 2, 1];
    const split = parts.find((n) => (numbers * px) / n >= 4) ?? 1;
    const count = Math.floor((length * PER_INCH[unit] * split) / numbers + 1e-9);
    let path = "";
    const labels: { at: number; text: string }[] = [];
    for (let i = 0; i <= count; i++) {
      const value = (i * numbers) / split;
      const at = Math.min(Math.round(value * px), size - 1) + 0.5;
      const long = i % split === 0;
      const reach = long ? RULER : (i * 2) % split === 0 ? 9 : 5;
      path += down ? `M${RULER} ${at}h${-reach}` : `M${at} ${RULER}v${-reach}`;
      if (long) labels.push({ at, text: String(value) });
    }
    return { path, labels };
  }, [length, size, scale, unit, down]);
  // Measured from the nearer edge, so even margins get even marks.
  const near = Math.round(from * scale);
  const far = size - Math.round((length - to) * scale);
  return (
    <svg
      aria-hidden
      className="absolute overflow-visible bg-sidebar"
      style={
        down
          ? { left: -RULER, top: 0, width: RULER, height: size }
          : { left: 0, top: -RULER, width: size, height: RULER }
      }
    >
      <path d={ticks.path} stroke="var(--ring)" fill="none" />
      <path
        d={[near, Math.round((near + far) / 2), far]
          .map((at) => (down ? `M${RULER} ${at}h-${RULER - 4}` : `M${at} ${RULER}v-${RULER - 4}`))
          .join("")}
        stroke="var(--foreground)"
        strokeWidth={2}
        fill="none"
      />
      {ticks.labels.map((l) => (
        <text
          key={l.text}
          x={down ? 1 : l.at + 2.5}
          y={down ? l.at + 8.5 : 8}
          fill="var(--muted-foreground)"
          className="text-[9px] tabular-nums"
        >
          {l.text}
        </text>
      ))}
    </svg>
  );
});

/** Lines thinner than a screen pixel can vanish, so on screen they are drawn a
    pixel wide and fainter instead. The logo has its own scale and is left
    alone. Exports and prints are not touched. */
function forScreen(svg: string, scale: number) {
  const line = /<g transform="[^"]*scale\([\s\S]*?<\/g>|stroke-width="([\d.]+)"/g;
  return svg.replace(line, (all, width) => {
    if (!width) return all;
    const px = Number(width) * scale;
    return px < 1
      ? `stroke-width="${(1 / scale).toFixed(3)}" stroke-opacity="${px.toFixed(3)}"`
      : all;
  });
}

/** One page as an image. A new drawing fades in over the old one. `step` is
    about how many screen pixels there are for each unit of the drawing.
    While one is still being painted only the latest waits, so quick changes
    never pile up. */
const Sheet = memo(function Sheet({ svg, label, step }: { svg: string; label: string; step: number }) {
  // The drawing on show, then the one it covers.
  const [urls, setUrls] = useState<string[]>([]);
  const live = useRef(new Set<string>());
  const drawing = useMemo(() => forScreen(svg, step), [svg, step]);
  const drawn = useRef("");
  const painting = useRef(false);
  const waiting = useRef<string | null>(null);
  // Let go of drawings that are no longer on show.
  useEffect(() => {
    live.current.forEach((url) => {
      if (urls.includes(url)) return;
      URL.revokeObjectURL(url);
      live.current.delete(url);
    });
  }, [urls]);
  const show = useCallback((drawing: string) => {
    painting.current = true;
    const url = URL.createObjectURL(new Blob([drawing], { type: "image/svg+xml" }));
    live.current.add(url);
    setUrls(([old]) => (old && live.current.has(old) ? [url, old] : [url]));
  }, []);
  /** The frame after the next one starts once this drawing is on screen. */
  const painted = () =>
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        painting.current = false;
        const next = waiting.current;
        waiting.current = null;
        if (next !== null) show(next);
      }),
    );
  useEffect(() => {
    let latest = true;
    // Finding the zoom that fits can take a few tries before anything is
    // painted; only the last one is drawn.
    queueMicrotask(() => {
      if (!latest || drawn.current === drawing) return;
      drawn.current = drawing;
      if (painting.current) waiting.current = drawing;
      else show(drawing);
    });
    return () => {
      latest = false;
    };
  }, [drawing, show]);
  useEffect(() => {
    const all = live.current;
    return () => {
      all.forEach((url) => URL.revokeObjectURL(url));
      all.clear();
      drawn.current = "";
      painting.current = false;
      waiting.current = null;
    };
  }, []);

  /** Once the new drawing covers the old one, drop that. */
  const settle = (url: string) =>
    setTimeout(() => setUrls((now) => (now.length > 1 && now[0] === url ? [url] : now)), 150);

  return urls
    .map((url, i) => (
      <img
        key={url}
        alt={i ? "" : label}
        src={url}
        draggable={false}
        onLoad={(e) => {
          if (i) return;
          if (urls.length > 1) fadeIn(e.currentTarget);
          settle(url);
          painted();
        }}
        className="absolute inset-0 size-full"
      />
    ))
    .reverse();
});

/** "1:1", drawn like the other icons. */
const ActualSize = createLucideIcon("actual-size", [
  ["path", { d: "m4 9 3-3v12", key: "a" }],
  ["path", { d: "m16 9 3-3v12", key: "b" }],
  ["path", { d: "M12 9.5h.01", key: "c" }],
  ["path", { d: "M12 15.5h.01", key: "d" }],
]);
const SIZES = [0.25, 0.5, 0.75, 1, 1.5, 2, 4];

/** Undo on the left, zoom in the middle, sheets on the right. */
function Toolbar() {
  const { view, act } = useApp();
  const zoom = useZoom();
  const { rulers } = view.app;
  /** After a choice the keys go to the sheet, not back to the list. */
  const chosen = useRef(false);
  const choose = (go: () => void) => () => {
    chosen.current = true;
    go();
  };
  return (
    <div className="line-b grid h-9 shrink-0 grid-cols-[1fr_auto_1fr] items-center bg-background px-1">
      <div className="flex gap-1">
        <IconButton icon={Undo2} name="Undo" keys="Ctrl+Z" disabled={!view.can_undo} onClick={() => void act("history", { back: true })} />
        <IconButton icon={Redo2} name="Redo" keys="Ctrl+Y" disabled={!view.can_redo} onClick={() => void act("history", { back: false })} />
        <IconButton
          icon={RulerIcon}
          name="Rulers"
          pressed={rulers}
          onClick={() => void act("app_setting", { key: "rulers", value: String(!rulers) })}
        />
      </div>
      <div className="flex gap-1">
        <IconButton
          icon={ActualSize}
          name="Actual Size"
          keys="Ctrl+1"
          pressed={Math.abs(zoom.value - 1) < 0.001}
          onClick={() => zoom.to(1)}
        />
        <IconButton icon={Minus} name="Zoom Out" keys="Ctrl+-" onClick={() => zoom.by(0.8)} />
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button variant="outline" aria-label="Zoom" className="w-16 font-normal tabular-nums">
              {Math.round(zoom.value * 100)}%
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent
            align="center"
            className="w-40"
            onCloseAutoFocus={(e) => {
              if (chosen.current) e.preventDefault();
              chosen.current = false;
            }}
          >
            <DropdownMenuItem onSelect={choose(zoom.fit)}>
              Fit Sheet<DropdownMenuShortcut className="tracking-normal">Ctrl+0</DropdownMenuShortcut>
            </DropdownMenuItem>
            <DropdownMenuSeparator />
            {SIZES.map((v) => (
              <DropdownMenuItem key={v} className="tabular-nums" onSelect={choose(() => zoom.to(v))}>
                {v * 100}%
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
        <IconButton icon={Plus} name="Zoom In" keys="Ctrl+=" onClick={() => zoom.by(1.25)} />
        <IconButton icon={Maximize} name="Fit Sheet" keys="Ctrl+0" onClick={zoom.fit} />
      </div>
      <div className="flex justify-end">
        <Pages />
      </div>
    </div>
  );
}

/** Which sheet of several is on show. */
const Pages = memo(function Pages() {
  const { view, act } = useApp();
  if (view.pages < 2) return null;
  const go = (by: number) => void act("show_page", { page: view.page + by });
  const last = view.page + 1 >= view.pages;
  return (
    <span className="flex shrink-0 items-center gap-1 whitespace-nowrap tabular-nums">
      <IconButton icon={ChevronLeft} name="Previous Sheet" disabled={!view.svg || view.page === 0} onClick={() => go(-1)} />
      <span>
        <span className="@max-[520px]:hidden">Sheet </span>
        {view.page + 1} / {view.pages}
      </span>
      <IconButton icon={ChevronRight} name="Next Sheet" disabled={!view.svg || last} onClick={() => go(1)} />
    </span>
  );
});

/** A frame around the target the panel is about. Only on screen. */
const Picked = memo(function Picked({ box, w, h }: { box: View["covers"][number]; w: number; h: number }) {
  if (!box) return null;
  const [x0, y0, x1, y1] = box;
  const at = (v: number, all: number) => `${(v / all) * 100}%`;
  return (
    <div className="pointer-events-none absolute inset-0 overflow-hidden">
      <div
        className="absolute outline-2 outline-offset-2 outline-neutral-900 outline-dashed"
        style={{ left: at(x0, w), top: at(y0, h), width: at(x1 - x0, w), height: at(y1 - y0, h) }}
      />
    </div>
  );
});

type Box = View["parts"][number]["boxes"][number];
interface Hit {
  id: string;
  label: string;
  box: Box;
}
/** This near something thin still counts, in pixels. */
const NEAR = 5;

/** What is under a point of the sheet: the smallest thing there. Lines come
    after shapes, then the grid behind them, then the paper. */
function hitAt(view: View, x: number, y: number, scale: number): Hit | null {
  const [w, h] = view.paper_size;
  if (x < 0 || y < 0 || x > w || y > h) return null;
  const near = NEAR / scale;
  let best: Hit = { id: "/paper/size", label: "Paper", box: [0, 0, w, h] };
  let rank: [number, number] = [3, 0];
  for (const { id, label, boxes } of view.parts) {
    for (const box of boxes) {
      const [bw, bh] = [box[2] - box[0], box[3] - box[1]];
      const [px, py] = [Math.max(0, near - bw / 2), Math.max(0, near - bh / 2)];
      if (x < box[0] - px || x > box[2] + px || y < box[1] - py || y > box[3] + py) continue;
      const line = (px > 0) !== (py > 0);
      const kind = id === "/grid/square" ? 2 : line ? 1 : 0;
      const area = (bw + 2 * px) * (bh + 2 * py);
      if (kind > rank[0] || (kind === rank[0] && area >= rank[1])) continue;
      best = { id, label, box };
      rank = [kind, area];
    }
  }
  return best;
}

/** The target under a point of the sheet, by its number. */
function targetAt(view: View, x: number, y: number): number | null {
  let best: number | null = null;
  let least = Infinity;
  view.covers.forEach((box, n) => {
    if (!box || x < box[0] || x > box[2] || y < box[1] || y > box[3]) return;
    const area = (box[2] - box[0]) * (box[3] - box[1]);
    if (area < least) [best, least] = [n, area];
  });
  return best;
}

/** A frame and a name for what a click would open. Drawn again on its own, as
    the pointer moves often. */
function Hover({ report, scale }: { report: RefObject<(h: Hit | null) => void>; scale: number }) {
  const { view } = useApp();
  const [hit, setHit] = useState<Hit | null>(null);
  useLayoutEffect(() => {
    report.current = (h) =>
      setHit((now) => (now && h && now.id === h.id && now.box === h.box ? now : h));
  }, [report]);
  // It may have moved.
  useEffect(() => setHit(null), [view.svg]);
  // These are behind everything else: a frame would nearly always be on.
  if (!hit || hit.id === "/paper/size" || hit.id === "/grid/square") return null;
  const [x0, y0, x1, y1] = hit.box.map((v) => v * scale) as Box;
  return (
    <div
      className="pointer-events-none absolute z-10 rounded-[2px] outline-[1.5px] outline-offset-3 outline-neutral-900"
      style={{ left: x0, top: y0, width: x1 - x0, height: y1 - y0 }}
    >
      <span
        className={cn(
          "absolute left-1/2 -translate-x-1/2 rounded-md bg-neutral-900 px-2 py-0.5 text-xs whitespace-nowrap text-neutral-50",
          y0 >= 28 ? "bottom-full mb-2" : "top-full mt-2",
        )}
      >
        {hit.label}
      </span>
    </div>
  );
}

/** A part of the info bar that opens its setting. */
const Info = (props: React.ComponentProps<typeof Button>) => (
  <Button variant="ghost" size="xs" className="text-xs font-normal tabular-nums" {...props} />
);

/** What matters before printing: the paper on the left, the scale on the centre
    line, the distance on the right. The scale gives way when something doesn't
    fit. */
const InfoBar = memo(function InfoBar() {
  const { view, goTo } = useApp();
  const paper = view.paper.find((f) => f.id === "/paper/size");
  // "Letter 8.5 x 11 in" without its size, which can be turned or typed.
  const label = paper?.options.find(([value]) => value === paper.value)?.[1] ?? "";
  const name = label.replace(/ [\d.]+ \u00d7.*/, "");
  const size = view.paper_size.map((v) => +(v * PER_INCH[view.length_unit]).toFixed(2));
  return (
    <footer className="line-t grid h-7 shrink-0 grid-cols-[1fr_auto_1fr] items-center overflow-hidden bg-sidebar px-[7px] whitespace-nowrap">
      <div className="flex min-w-0">
        <Info onClick={() => goTo("/paper/size")}>
          <span>
            {name}
            <span className="@max-[560px]:hidden">
              , {size.join(" \u00d7 ")} {view.length_unit}
            </span>
          </span>
        </Info>
      </div>
      {view.short ? (
        <span role="status" className="text-xs">{view.short}</span>
      ) : (
        <Info onClick={() => goTo("/grid/square")}>{view.square.join(" = ")}</Info>
      )}
      <div className="flex min-w-0 justify-end">
        <Info onClick={() => goTo("/distance")}>{view.distance}</Info>
      </div>
    </footer>
  );
});

/** Real pixels per inch of the screen the window is on. */
function useScreenPpi() {
  const [ppi, setPpi] = useState(96);
  useEffect(() => {
    let timer = 0;
    const read = () => void host.screenPpi().then(setPpi);
    const soon = () => {
      clearTimeout(timer);
      timer = window.setTimeout(read, 200);
    };
    read();
    addEventListener("resize", soon);
    const off = getCurrentWindow().onMoved(soon);
    return () => {
      clearTimeout(timer);
      removeEventListener("resize", soon);
      void off.then((f) => f());
    };
  }, []);
  return ppi;
}

/** Real pixels for each CSS pixel, which another screen may change. */
function useDensity() {
  const [density, setDensity] = useState(devicePixelRatio);
  useEffect(() => {
    const m = matchMedia(`(resolution: ${density}dppx)`);
    const go = () => setDensity(devicePixelRatio);
    go();
    m.addEventListener("change", go);
    return () => m.removeEventListener("change", go);
  }, [density]);
  return density;
}

/** `scale`, but only once it has stopped changing. Until then the drawing that
    is there is stretched, which costs next to nothing. Drawing it again for
    every frame of a zoom keeps the graphics card busy. */
function useCalm(scale: number) {
  const [calm, setCalm] = useState(scale);
  /** The first ones, while the window opens, are used right away. */
  const open = useRef(false);
  useEffect(() => {
    const timer = setTimeout(() => (open.current = true), 500);
    return () => clearTimeout(timer);
  }, []);
  useLayoutEffect(() => {
    if (calm === scale) return;
    // Too far from what is there, it would look blurred or waste memory.
    if (!open.current || Math.abs(Math.log2(scale / calm)) > 1) return setCalm(scale);
    const timer = setTimeout(() => setCalm(scale), 120);
    return () => clearTimeout(timer);
  }, [scale, calm]);
  return calm;
}

export function Preview() {
  const { view, act, goTo, left: section, right: tool, narrow } = useApp();
  /** A panel lies over the sheet: a press only closes it. */
  const covered = narrow && !!(section || tool);
  const zoom = useZoom();
  const ppi = useScreenPpi();
  const density = useDensity();
  const point = useRef<(h: Hit | null) => void>(() => {});
  const [space, setSpace] = useState(false);
  const [held, setHeld] = useState(false);
  /** The canvas inside its scroll bars. */
  const [room, setRoom] = useState([0, 0] as [number, number]);
  const area = useRef<HTMLDivElement>(null);
  const paper = useRef<HTMLDivElement>(null);
  const [w, h] = view.paper_size;
  const [left, top, right, bottom] = view.grid_box;
  /** Room for the rulers, if they are on. */
  const ruler = view.app.rulers ? RULER : 0;
  const scale = ppi * zoom.value;
  const calm = useCalm(scale);
  // Redrawn in steps, not for every small change.
  const step = 2 ** (Math.floor(Math.log2((calm * density) / 1000) * 4) / 4);
  // Whole, even pixels: the sheet's edges and its middle are sharp.
  const pixels = (v: number, scale: number) => Math.max(2, Math.round((v * scale) / 2) * 2);
  const [pw, ph] = [pixels(w, scale), pixels(h, scale)];
  /** As large as the sheet was last drawn. */
  const [cw, ch] = [pixels(w, calm), pixels(h, calm)];
  const [x, y] = [
    Math.max(EDGE + ruler, Math.floor((room[0] - pw + ruler) / 2)),
    Math.max(EDGE + ruler, Math.floor((room[1] - ph + ruler) / 2)),
  ];

  const fitValue = useCallback(() => {
    const el = area.current;
    if (!el) return 1;
    const free = 2 * EDGE + ruler;
    // Measured without scroll bars, which a fitted sheet doesn't have.
    return clampZoom(
      Math.min((el.offsetWidth - free) / (w * ppi), (el.offsetHeight - free) / (h * ppi)),
    );
  }, [w, h, ppi, ruler]);

  /** Until the user zooms, the whole sheet stays in view. */
  const fitted = useRef(true);
  const now = useRef(zoom.value);
  /** Where a running zoom ends, so quick clicks add up. */
  const goal = useRef(zoom.value);
  const stop = useRef(() => {});
  const keep = useRef<{ x: number; y: number; fx: number; fy: number } | null>(null);
  const { set, bind } = zoom;

  /** Zoom while keeping one point of the sheet still on screen. */
  const place = useCallback(
    (v: number, atX?: number, atY?: number) => {
      const a = area.current?.getBoundingClientRect();
      const p = paper.current?.getBoundingClientRect();
      if (a && p?.width) {
        const cx = atX ?? a.x + a.width / 2;
        const cy = atY ?? a.y + a.height / 2;
        keep.current = { x: cx, y: cy, fx: (cx - p.x) / p.width, fy: (cy - p.y) / p.height };
      }
      now.current = v;
      set(v);
    },
    [set],
  );
  useLayoutEffect(() => {
    const k = keep.current;
    const p = paper.current?.getBoundingClientRect();
    if (!k || !p || !area.current) return;
    keep.current = null;
    area.current.scrollLeft += p.x + k.fx * p.width - k.x;
    area.current.scrollTop += p.y + k.fy * p.height - k.y;
  }, [scale]);

  const jump = useCallback(
    (to: number, atX?: number, atY?: number) => {
      stop.current();
      goal.current = to;
      place(to, atX, atY);
    },
    [place],
  );
  const ease = useCallback(
    (to: number) => {
      if (still()) return jump(to);
      stop.current();
      goal.current = to;
      stop.current = glide(now.current, to, place);
    },
    [jump, place],
  );
  useEffect(() => {
    const free = (v: number) => {
      fitted.current = false;
      ease(clampZoom(v));
    };
    bind({
      to: free,
      by: (k) => free(goal.current * k),
      fit: () => {
        fitted.current = true;
        ease(fitValue());
      },
    });
  }, [bind, ease, fitValue]);

  useLayoutEffect(() => {
    const el = area.current;
    if (!el) return;
    const go = () => {
      const [cw, ch] = [el.clientWidth, el.clientHeight];
      setRoom((now) => (now[0] === cw && now[1] === ch ? now : [cw, ch]));
      if (fitted.current) jump(fitValue());
    };
    go();
    const watch = new ResizeObserver(go);
    watch.observe(el);
    return () => watch.disconnect();
  }, [fitValue, jump]);

  useEffect(() => {
    const el = area.current;
    if (!el) return;
    const wheel = (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      fitted.current = false;
      jump(clampZoom(now.current * Math.exp(-e.deltaY / 500)), e.clientX, e.clientY);
    };
    // Otherwise the middle button also starts the browser's own scrolling.
    const press = (e: MouseEvent) => e.button === 1 && e.preventDefault();
    const down = (e: KeyboardEvent) => {
      if (e.code !== "Space") return;
      const on = document.activeElement;
      // A button that was only clicked doesn't want the key.
      const clicked = on instanceof HTMLButtonElement && !on.matches(":focus-visible");
      if (on !== document.body && !el.contains(on) && !clicked) return;
      e.preventDefault();
      setSpace(true);
    };
    const up = (e: KeyboardEvent) => e.code === "Space" && setSpace(false);
    const away = () => setSpace(false);
    el.addEventListener("wheel", wheel, { passive: false });
    el.addEventListener("mousedown", press);
    // Before a button that has the focus gets it.
    addEventListener("keydown", down, true);
    addEventListener("keyup", up);
    addEventListener("blur", away);
    return () => {
      el.removeEventListener("wheel", wheel);
      el.removeEventListener("mousedown", press);
      removeEventListener("keydown", down, true);
      removeEventListener("keyup", up);
      removeEventListener("blur", away);
    };
  }, [jump]);

  /** The target the menu is for. It keeps its frame while the menu is open. */
  const [chosen, setChosen] = useState(0);
  const menu = useRef(false);
  const onMenu = (e: React.MouseEvent) => {
    const p = paper.current?.getBoundingClientRect();
    const n = p && targetAt(view, ((e.clientX - p.x) / pw) * w, ((e.clientY - p.y) / ph) * h);
    const box = n != null && view.covers[n];
    if (!box || covered || held) return e.preventDefault();
    setChosen(n);
    menu.current = true;
    point.current({ id: `/layout/spots/${n}/x`, label: `Target ${n + 1}`, box });
  };
  const change = (what: Changes["change_target"]["act"]) => () =>
    act("change_target", { target: chosen, act: what });

  /** Where the button went down, while it could still be a click. */
  const press = useRef<[number, number] | null>(null);
  /** Open the setting for what is under the pointer. */
  const pick = (e: React.PointerEvent) => {
    const p = paper.current?.getBoundingClientRect();
    const hit = p && hitAt(view, ((e.clientX - p.x) / pw) * w, ((e.clientY - p.y) / ph) * h, pw / w);
    if (!hit) return;
    point.current(null);
    const own = /^\/layout\/spots\/(\d+)\//.exec(hit.id);
    const target = own && Number(own[1]);
    if (target !== null && target !== view.hand?.picked) void act("pick_target", { target });
    goTo(hit.id);
  };

  const grab = useRef<[number, number] | null>(null);
  const drop = () => {
    grab.current = null;
    setHeld(false);
  };

  return (
    <main className="@container flex min-w-0 flex-1 flex-col">
      <Toolbar />
      <ContextMenu
        onOpenChange={(on) => {
          menu.current = on;
          if (!on) point.current(null);
        }}
      >
        <ContextMenuTrigger asChild onContextMenu={onMenu}>
          <div
            ref={area}
            tabIndex={-1}
            className="canvas min-h-0 flex-1 overflow-auto"
            style={{ cursor: held ? "grabbing" : space ? "grab" : undefined }}
            onPointerDown={(e) => {
              const a = e.currentTarget.getBoundingClientRect();
              const onBar = e.clientX - a.x >= room[0] || e.clientY - a.y >= room[1];
              if (e.button > 1 || onBar || covered) return;
              grab.current = [e.clientX, e.clientY];
              press.current = e.button === 0 && !space ? grab.current : null;
              if (!press.current) setHeld(true);
              e.currentTarget.setPointerCapture(e.pointerId);
            }}
            onPointerMove={(e) => {
              const from = grab.current;
              const start = press.current;
              if (start && Math.hypot(e.clientX - start[0], e.clientY - start[1]) > 4) {
                press.current = null;
                point.current(null);
                setHeld(true);
              }
              if (from) {
                e.currentTarget.scrollLeft -= e.clientX - from[0];
                e.currentTarget.scrollTop -= e.clientY - from[1];
                grab.current = [e.clientX, e.clientY];
              }
              const p = paper.current?.getBoundingClientRect();
              if (!p) return;
              const [cx, cy] = [((e.clientX - p.x) / pw) * w, ((e.clientY - p.y) / ph) * h];
              const hit = hitAt(view, cx, cy, pw / w);
              if (held || menu.current) return;
              point.current(space ? null : hit);
              e.currentTarget.toggleAttribute("data-hit", !!hit);
            }}
            onPointerUp={(e) => {
              if (press.current) pick(e);
              press.current = null;
            }}
            onLostPointerCapture={drop}
            onPointerLeave={() => {
              if (!menu.current) point.current(null);
            }}
          >
            <div className="relative" style={{ width: x + pw + EDGE, height: y + ph + EDGE }}>
              <div
                ref={paper}
                className="absolute bg-white"
                style={{ left: x, top: y, width: pw, height: ph }}
              >
                <div
                  className="absolute top-0 left-0 origin-top-left"
                  style={{
                    width: cw,
                    height: ch,
                    ...(calm !== scale && {
                      transform: `scale(${pw / cw}, ${ph / ch})`,
                      willChange: "transform",
                    }),
                  }}
                >
                  <Sheet svg={view.svg} label={view.title} step={step} />
                </div>
                {section === "layout" && view.hand && view.hand.total > 0 && (
                  <Picked box={view.covers[view.hand.picked] ?? null} w={w} h={h} />
                )}
                <Hover report={point} scale={pw / w} />
                {ruler > 0 && (
                  <>
                    <Ruler length={w} size={pw} unit={view.length_unit} from={left} to={right} />
                    <Ruler down length={h} size={ph} unit={view.length_unit} from={top} to={bottom} />
                  </>
                )}
              </div>
            </div>
          </div>
        </ContextMenuTrigger>
        <ContextMenuContent className="w-40" onCloseAutoFocus={(e) => e.preventDefault()}>
          <ContextMenuItem
            onSelect={() =>
              void change("edit")().then((ok) => ok && goTo(`/layout/spots/${chosen}/x`))
            }
          >
            Edit
          </ContextMenuItem>
          <ContextMenuItem onSelect={change("duplicate")}>Duplicate</ContextMenuItem>
          <ContextMenuItem onSelect={change("center")}>Center on Sheet</ContextMenuItem>
          <ContextMenuSeparator />
          <ContextMenuItem
            variant="destructive"
            disabled={view.covers.length < 2}
            onSelect={change("delete")}
          >
            Delete
          </ContextMenuItem>
        </ContextMenuContent>
      </ContextMenu>
      <InfoBar />
    </main>
  );
}
