import { PanelLeft, PanelRight } from "lucide-react";
import { StrictMode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { Tooltip } from "radix-ui";
import { createRoot } from "react-dom/client";
import { Toaster } from "sonner";
import "./app.css";
import { LeftPanel } from "./components/LeftPanel";
import { Preview } from "./components/Preview";
import { RightPanel } from "./components/RightPanel";
import { TitleBar } from "./components/TitleBar";
import { host } from "./lib/api";
import { cn } from "./lib/cn";
import { riseIn } from "./lib/motion";
import { AppProvider, useApp, type Side } from "./lib/store";
import { ZoomProvider } from "./lib/zoom";

const NARROW = "(width < 1100px)";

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

function Shell() {
  const { pane, showPane, side, setSide } = useApp();
  const narrow = useNarrow();
  const body = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (body.current) riseIn([...body.current.children]);
    void document.fonts.ready.then(host.ready);
  }, []);
  useEffect(() => {
    if (!narrow) setSide(null);
  }, [narrow, setSide]);
  useEffect(() => {
    // Escape closes what is on top: a pane first, then a panel over the sheet.
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      if (pane !== "target") showPane("target");
      else setSide(null);
    };
    const press = (e: PointerEvent) => {
      if (e.target instanceof Element && e.target.closest("main")) setSide(null);
    };
    addEventListener("keydown", key);
    addEventListener("pointerdown", press);
    return () => {
      removeEventListener("keydown", key);
      removeEventListener("pointerdown", press);
    };
  }, [pane, showPane, setSide]);

  const panel = (which: Side) =>
    cn(
      "flex shrink-0 flex-col bg-panel",
      which === "left" ? "w-[316px] border-r border-line" : "w-[320px] border-l border-line",
      narrow && "absolute inset-y-0 z-40",
      narrow && (which === "left" ? "left-10" : "right-10"),
      narrow && side !== which && "hidden",
    );
  const rail = (which: Side) => {
    const Icon = which === "left" ? PanelLeft : PanelRight;
    const name = which === "left" ? "Target and Grid" : "Options and Export";
    return (
      narrow && (
        <div className={cn("w-10 shrink-0 bg-panel pt-2", which === "left" ? "border-r border-line" : "border-l border-line")}>
          <button
            type="button"
            aria-label={name}
            title={name}
            aria-expanded={side === which}
            onClick={() => setSide(side === which ? null : which)}
            className="mx-auto grid size-8 place-items-center rounded-[4px] hover:bg-raised aria-expanded:bg-bone aria-expanded:text-ink"
          >
            <Icon size={16} strokeWidth={1.5} />
          </button>
        </div>
      )
    );
  };
  return (
    <div className="flex h-full flex-col">
      <TitleBar />
      <div ref={body} className="relative flex min-h-0 flex-1">
        {rail("left")}
        <aside aria-label="Target and Grid" className={panel("left")}>
          <div className="panel-scroll min-h-0 flex-1 pb-4">
            <LeftPanel />
          </div>
        </aside>
        <Preview />
        <aside aria-label="Options and Export" className={panel("right")}>
          <RightPanel />
        </aside>
        {rail("right")}
      </div>
      <Toaster
        position="bottom-center"
        offset={48}
        toastOptions={{
          className: "!rounded-[6px] !border-edge !bg-raised !font-sans !text-[13px] !text-fg",
        }}
      />
    </div>
  );
}

addEventListener("contextmenu", (e) => {
  if (!(e.target instanceof HTMLInputElement)) e.preventDefault();
});

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <AppProvider>
      <ZoomProvider>
        <Tooltip.Provider delayDuration={150} disableHoverableContent>
          <Shell />
        </Tooltip.Provider>
      </ZoomProvider>
    </AppProvider>
  </StrictMode>,
);
