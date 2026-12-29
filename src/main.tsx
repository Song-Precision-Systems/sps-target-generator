import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { StrictMode, useEffect, useLayoutEffect, useRef } from "react";
import { createRoot } from "react-dom/client";
import { Toaster } from "@/components/ui/sonner";
import { TooltipProvider } from "@/components/ui/tooltip";
import "./app.css";
import { Panel, Rail } from "./components/Panels";
import { Preview } from "./components/Preview";
import { TitleBar } from "./components/TitleBar";
import { host } from "./lib/api";
import { riseIn } from "./lib/motion";
import { AppProvider, useApp } from "./lib/store";
import { ZoomProvider } from "./lib/zoom";

function Shell() {
  const { view, close, narrow } = useApp();
  const body = useRef<HTMLDivElement>(null);
  const light = view.app.light_mode;
  useLayoutEffect(() => {
    document.documentElement.classList.toggle("dark", !light);
    void getCurrentWebviewWindow().setBackgroundColor(light ? "#ffffff" : "#0a0a0a");
  }, [light]);
  useLayoutEffect(() => {
    if (body.current) riseIn([...body.current.children]);
    void document.fonts.ready.then(host.ready);
  }, []);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
      if (e.target instanceof HTMLInputElement) return e.target.blur();
      close("right");
      if (narrow) close("left");
    };
    const press = (e: PointerEvent) => {
      if (!narrow || !(e.target instanceof Element) || !e.target.closest("main")) return;
      close("left");
      close("right");
    };
    addEventListener("keydown", key);
    addEventListener("pointerdown", press);
    return () => {
      removeEventListener("keydown", key);
      removeEventListener("pointerdown", press);
    };
  }, [close, narrow]);
  const parts = [
    <Rail key="left" side="left" />,
    <Panel key="left panel" side="left" />,
    <Preview key="preview" />,
    <Panel key="right panel" side="right" />,
    <Rail key="right" side="right" />,
  ];
  return (
    <div className="flex h-full flex-col">
      <TitleBar />
      <div ref={body} className="relative flex min-h-0 flex-1">
        {view.app.swap_bars ? parts.reverse() : parts}
      </div>
    </div>
  );
}

addEventListener("contextmenu", (e) => {
  if (!(e.target instanceof HTMLInputElement)) e.preventDefault();
});
for (const type of ["dragover", "drop"] as const) {
  addEventListener(type, (e) => {
    if (!e.dataTransfer?.types.includes("Files")) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = "none";
  });
}

createRoot(document.getElementById("root")!).render(
  <StrictMode>
    <AppProvider>
      <ZoomProvider>
        <TooltipProvider delayDuration={400} disableHoverableContent>
          <Shell />
        </TooltipProvider>
      </ZoomProvider>
    </AppProvider>
    <Toaster theme="dark" position="bottom-center" offset={44} />
  </StrictMode>,
);
