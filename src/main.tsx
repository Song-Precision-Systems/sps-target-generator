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
  const { close, narrow } = useApp();
  const body = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (body.current) riseIn([...body.current.children]);
    void document.fonts.ready.then(host.ready);
  }, []);
  useEffect(() => {
    // Escape closes the tool that is open, or whatever lies over the sheet.
    const key = (e: KeyboardEvent) => {
      if (e.key !== "Escape" || e.defaultPrevented) return;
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
  return (
    <div className="flex h-full flex-col">
      <TitleBar />
      <div ref={body} className="relative flex min-h-0 flex-1">
        <Rail side="left" />
        <Panel side="left" />
        <Preview />
        <Panel side="right" />
        <Rail side="right" />
      </div>
      <Toaster theme="dark" position="bottom-center" offset={44} />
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
        <TooltipProvider delayDuration={400} disableHoverableContent>
          <Shell />
        </TooltipProvider>
      </ZoomProvider>
    </AppProvider>
  </StrictMode>,
);
