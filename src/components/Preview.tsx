import { animate, type JSAnimation } from "animejs";
import { ChevronLeft, ChevronRight, Minus, Plus } from "lucide-react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { memo, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { ReactNode, RefObject } from "react";
import { host, type Field, type LengthUnit, type View } from "../lib/api";
import { cn } from "../lib/cn";
import { fadeIn, still } from "../lib/motion";
import { useActions, useApp } from "../lib/store";
import { clampZoom, useZoom } from "../lib/zoom";
import { FieldRow, TextValue } from "./fields";
import { Select, Tip } from "./ui";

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
      className="absolute overflow-visible bg-panel"
      style={
        down
          ? { left: -RULER, top: 0, width: RULER, height: size }
          : { left: 0, top: -RULER, width: size, height: RULER }
      }
    >
      <path d={ticks.path} stroke="var(--color-mute)" fill="none" />
      <path
        d={[near, Math.round((near + far) / 2), far]
          .map((at) => (down ? `M${RULER} ${at}h-${RULER - 4}` : `M${at} ${RULER}v-${RULER - 4}`))
          .join("")}
        stroke="var(--color-fg)"
        strokeWidth={2}
        fill="none"
      />
      {ticks.labels.map((l) => (
        <text
          key={l.text}
          x={down ? 1 : l.at + 2.5}
          y={down ? l.at + 8.5 : 8}
          fill="var(--color-dim)"
          className="font-mono text-[9px]"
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
    about how many screen pixels there are for each unit of the drawing. */
const Sheet = memo(function Sheet({ svg, label, step }: { svg: string; label: string; step: number }) {
  // The drawing on show, then the one it covers.
  const [urls, setUrls] = useState<string[]>([]);
  const live = useRef(new Set<string>());
  const drawing = useMemo(() => forScreen(svg, step), [svg, step]);
  const drawn = useRef("");
  // Let go of drawings that are no longer on show.
  useEffect(() => {
    live.current.forEach((url) => {
      if (urls.includes(url)) return;
      URL.revokeObjectURL(url);
      live.current.delete(url);
    });
  }, [urls]);
  useEffect(() => {
    let latest = true;
    // Finding the zoom that fits can take a few tries before anything is
    // painted; only the last one is drawn.
    queueMicrotask(() => {
      if (!latest || drawn.current === drawing) return;
      drawn.current = drawing;
      const url = URL.createObjectURL(new Blob([drawing], { type: "image/svg+xml" }));
      live.current.add(url);
      setUrls(([old]) => (old && live.current.has(old) ? [url, old] : [url]));
    });
    return () => {
      latest = false;
    };
  }, [drawing]);
  useEffect(() => {
    const all = live.current;
    return () => {
      all.forEach((url) => URL.revokeObjectURL(url));
      all.clear();
      drawn.current = "";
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
        }}
        className="absolute inset-0 size-full"
      />
    ))
    .reverse();
});

function ZoomButton({ className, ...rest }: React.ComponentProps<"button">) {
  return (
    <button
      type="button"
      className={cn(
        "grid w-7 place-items-center transition-colors duration-150 hover:bg-raised focus-visible:-outline-offset-2",
        className,
      )}
      {...rest}
    />
  );
}

/** Paper, zoom and, for custom paper, its size. */
const Toolbar = memo(function Toolbar({ paper }: { paper: Field[] }) {
  const { edit } = useActions();
  const zoom = useZoom();
  const [size, turn, margin, ...custom] = paper;
  const percent = Math.round(zoom.value * 100);
  return (
    <>
      <div className="line-below flex min-h-10 shrink-0 flex-wrap items-center justify-center gap-x-2.5 gap-y-1.5 px-4 py-1.5">
        {[size, turn].map(
          (f) =>
            f && (
              <Tip key={f.id} text={f.help}>
                <Select
                  boxed
                  label={f.label}
                  value={f.value}
                  options={f.options}
                  onChange={(v) => void edit(f.id, v)}
                />
              </Tip>
            ),
        )}
        {margin && (
          <Tip text={margin.help}>
            <label className="flex h-7 items-center gap-1.5 rounded-[6px] border border-line bg-raised px-2.5 text-[13px] hover:border-edge">
              <TextValue hug id={margin.id} label={margin.label} value={margin.value} nudge={margin.nudge} />
              margins
            </label>
          </Tip>
        )}
        <div className="flex h-7 items-stretch overflow-hidden rounded-[6px] border border-line font-mono text-[13px]">
          <ZoomButton aria-label="Zoom Out" onClick={() => zoom.by(0.8)}>
            <Minus size={14} strokeWidth={2} />
          </ZoomButton>
          <ZoomButton
            title="Fit Sheet"
            aria-label={`Fit Sheet, now ${percent}%`}
            className="w-14 border-x border-line text-xs"
            onClick={zoom.fit}
          >
            {percent}%
          </ZoomButton>
          <ZoomButton aria-label="Zoom In" onClick={() => zoom.by(1.25)}>
            <Plus size={14} strokeWidth={2} />
          </ZoomButton>
        </div>
        <Tip text="Shows the sheet at full size, before any printing.">
          <button
            type="button"
            aria-pressed={Math.abs(zoom.value - 1) < 0.001}
            onClick={() => zoom.to(1)}
            className="h-7 rounded-[6px] border border-line px-3 text-[13px] transition-colors duration-150 hover:bg-raised aria-pressed:border-bone aria-pressed:bg-bone aria-pressed:text-ink"
          >
            Actual Size
          </button>
        </Tip>
      </div>
      {custom.length > 0 && (
        <div className="line-below flex shrink-0 justify-center gap-6 px-4 [&>div]:w-44 [&>div]:border-0">
          {custom.map((f) => (
            <FieldRow key={f.id} field={f} />
          ))}
        </div>
      )}
    </>
  );
});

/** Which sheet of several is on show. */
function Pages() {
  const { view, act } = useApp();
  if (view.pages < 2) return null;
  const go = (by: number) => void act("show_page", { page: view.page + by });
  const arrow = (name: string, by: number, icon: ReactNode) => (
    <button
      type="button"
      aria-label={name}
      title={name}
      disabled={!view.svg || view.page + by < 0 || view.page + by >= view.pages}
      onClick={() => go(by)}
      className="grid size-6 place-items-center rounded-[4px] text-fg hover:bg-raised focus-visible:-outline-offset-2 disabled:pointer-events-none disabled:opacity-40"
    >
      {icon}
    </button>
  );
  return (
    <span className="flex shrink-0 items-center gap-1 text-fg">
      {arrow("Previous Sheet", -1, <ChevronLeft size={14} />)}
      Sheet {view.page + 1}/{view.pages}
      {arrow("Next Sheet", 1, <ChevronRight size={14} />)}
    </span>
  );
}

const UPDATE_NOTES = {
  latest: "LATEST",
  ready: "UPDATE READY",
  checking: "CHECKING",
  offline: "OFFLINE",
  unset: "",
  off: "",
};

/** A frame around the target the panel is about. Only on screen. */
const Picked = memo(function Picked({ box, w, h }: { box: View["covers"][number]; w: number; h: number }) {
  if (!box) return null;
  const [x0, y0, x1, y1] = box;
  const at = (v: number, all: number) => `${(v / all) * 100}%`;
  return (
    <div className="pointer-events-none absolute inset-0 overflow-hidden">
      <div
        data-picked
        className="absolute outline-2 outline-offset-2 outline-ink outline-dashed"
        style={{ left: at(x0, w), top: at(y0, h), width: at(x1 - x0, w), height: at(y1 - y0, h) }}
      />
    </div>
  );
});

type Cursor = [number, number] | null;
type Report = RefObject<(c: Cursor) => void>;

/** Where the pointer is on the sheet, or else how large the sheet is. The
    pointer moves often, so nothing but this is drawn again when it does. */
function Readout({ report }: { report: Report }) {
  const { view } = useApp();
  const [cursor, setCursor] = useState<Cursor>(null);
  useLayoutEffect(() => {
    report.current = setCursor;
  }, [report]);
  const k = PER_INCH[view.length_unit];
  const places = view.length_unit === "in" ? 2 : 1;
  const [w, h] = view.paper_size;
  return cursor
    ? `${(cursor[0] * k).toFixed(places)}, ${(cursor[1] * k).toFixed(places)} ${view.length_unit}`
    : `${+(w * k).toFixed(places)} \u00d7 ${+(h * k).toFixed(places)} ${view.length_unit}`;
}

function StatusBar({ report }: { report: Report }) {
  const { view, update, showPane } = useApp();
  const note = UPDATE_NOTES[update.state];
  return (
    <footer className="line-above flex h-8 shrink-0 items-center gap-6 overflow-hidden px-4 font-mono text-xs whitespace-nowrap text-dim">
      <span className="min-w-0 truncate">
        SQ {view.square[0]} = <span className="text-fg">{view.square[1]}</span> @ {view.distance}
      </span>
      {view.short ? (
        <span className="shrink-0 text-fg">{view.short}</span>
      ) : (
        <span className="min-w-0 truncate max-[1300px]:hidden">{view.summary}</span>
      )}
      <Pages />
      <span className="flex-1" />
      <span className="shrink-0 max-[1180px]:hidden">
        <Readout report={report} />
      </span>
      <span className="shrink-0 max-[1180px]:hidden">{view.render_ms.toFixed(1)} ms</span>
      <button
        type="button"
        className="flex shrink-0 items-center gap-2 hover:text-fg focus-visible:-outline-offset-1"
        onClick={() => showPane("updates")}
      >
        {note && <span className="size-1.5 rounded-full bg-bone" />}v{view.version}
        {note && ` ${note}`}
      </button>
    </footer>
  );
}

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

export function Preview() {
  const { view, act, showPane } = useApp();
  const zoom = useZoom();
  const ppi = useScreenPpi();
  const density = useDensity();
  const report = useRef<(c: Cursor) => void>(() => {});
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
  // Redrawn in steps while zooming, not on every frame.
  const step = 2 ** (Math.floor(Math.log2((scale * density) / 1000) * 4) / 4);
  // Whole, even pixels: the sheet's edges and its middle are sharp.
  const [pw, ph] = [w, h].map((v) => Math.max(2, Math.round((v * scale) / 2) * 2)) as [number, number];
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
  const moving = useRef<JSAnimation>(null);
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
      moving.current?.cancel();
      goal.current = to;
      place(to, atX, atY);
    },
    [place],
  );
  const ease = useCallback(
    (to: number) => {
      if (still()) return jump(to);
      moving.current?.cancel();
      goal.current = to;
      const s = { v: now.current };
      moving.current = animate(s, {
        v: to,
        duration: 160,
        ease: "outQuad",
        onUpdate: () => place(s.v),
        onComplete: () => place(to),
      });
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
      const free = document.activeElement === document.body || el.contains(document.activeElement);
      if (e.code !== "Space" || !free) return;
      e.preventDefault();
      setSpace(true);
    };
    const up = (e: KeyboardEvent) => e.code === "Space" && setSpace(false);
    const away = () => setSpace(false);
    el.addEventListener("wheel", wheel, { passive: false });
    el.addEventListener("mousedown", press);
    addEventListener("keydown", down);
    addEventListener("keyup", up);
    addEventListener("blur", away);
    return () => {
      el.removeEventListener("wheel", wheel);
      el.removeEventListener("mousedown", press);
      removeEventListener("keydown", down);
      removeEventListener("keyup", up);
      removeEventListener("blur", away);
    };
  }, [jump]);

  /** Where the button went down, while it could still be a click. */
  const press = useRef<[number, number] | null>(null);
  /** The smallest target under the pointer, for one inside another's label. */
  const pick = (e: React.PointerEvent) => {
    const p = paper.current?.getBoundingClientRect();
    if (!p) return;
    const [cx, cy] = [((e.clientX - p.x) / pw) * w, ((e.clientY - p.y) / ph) * h];
    const area = (n: number) => {
      const c = view.covers[n];
      return c ? (c[2] - c[0]) * (c[3] - c[1]) : Infinity;
    };
    const hit = view.covers
      .flatMap((c, n) => (c && cx >= c[0] && cx <= c[2] && cy >= c[1] && cy <= c[3] ? [n] : []))
      .sort((a, b) => area(a) - area(b))[0];
    if (hit === undefined) return;
    showPane("target");
    if (hit !== view.hand?.picked) void act("pick_target", { target: hit });
  };

  const grab = useRef<[number, number] | null>(null);
  const drop = () => {
    grab.current = null;
    setHeld(false);
  };

  return (
    <main className="flex min-w-0 flex-1 flex-col">
      <Toolbar paper={view.paper} />
      <div
        ref={area}
        tabIndex={-1}
        className="canvas min-h-0 flex-1 overflow-auto"
        style={{ cursor: held ? "grabbing" : space ? "grab" : undefined }}
        onPointerDown={(e) => {
          const a = e.currentTarget.getBoundingClientRect();
          const onBar = e.clientX - a.x >= room[0] || e.clientY - a.y >= room[1];
          if (e.button > 1 || onBar) return;
          grab.current = [e.clientX, e.clientY];
          press.current = e.button === 0 && !space ? grab.current : null;
          setHeld(true);
          e.currentTarget.setPointerCapture(e.pointerId);
        }}
        onPointerMove={(e) => {
          const from = grab.current;
          const start = press.current;
          if (start && Math.hypot(e.clientX - start[0], e.clientY - start[1]) > 4) press.current = null;
          if (from) {
            e.currentTarget.scrollLeft -= e.clientX - from[0];
            e.currentTarget.scrollTop -= e.clientY - from[1];
            grab.current = [e.clientX, e.clientY];
          }
          const p = paper.current?.getBoundingClientRect();
          if (!p) return;
          const [cx, cy] = [((e.clientX - p.x) / pw) * w, ((e.clientY - p.y) / ph) * h];
          report.current(cx >= 0 && cy >= 0 && cx <= w && cy <= h ? [cx, cy] : null);
        }}
        onPointerUp={(e) => {
          if (press.current) pick(e);
          press.current = null;
        }}
        onLostPointerCapture={drop}
        onPointerLeave={() => report.current(null)}
      >
        <div className="relative" style={{ width: x + pw + EDGE, height: y + ph + EDGE }}>
          <div
            ref={paper}
            className="absolute bg-white"
            style={{ left: x, top: y, width: pw, height: ph }}
          >
            <Sheet svg={view.svg} label={view.title} step={step} />
            {view.hand && view.hand.total > 0 && (
              <Picked box={view.covers[view.hand.picked] ?? null} w={w} h={h} />
            )}
            {ruler > 0 && (
              <>
                <Ruler length={w} size={pw} unit={view.length_unit} from={left} to={right} />
                <Ruler down length={h} size={ph} unit={view.length_unit} from={top} to={bottom} />
              </>
            )}
          </div>
        </div>
      </div>
      <StatusBar report={report} />
    </main>
  );
}
