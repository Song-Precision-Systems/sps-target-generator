import { X } from "lucide-react";
import { useApp } from "../lib/store";
import { AboutPane } from "./panes/AboutPane";
import { PresetsPane } from "./panes/PresetsPane";
import { SettingsPane } from "./panes/SettingsPane";
import { TargetPane } from "./panes/TargetPane";
import { UpdatesPane } from "./panes/UpdatesPane";
import { Choices } from "./fields";
import { Button, Section } from "./ui";

function ExportPanel() {
  const { view, exportSheet, busy, format } = useApp();
  const find = (id: string) => view.export.find((f) => f.id === id);
  const get = (id: string) => find(id)?.value;
  const choice = find("/export/format");
  const copies = get("/export/copies");
  const facts = [
    get("/export/dpi") ? `${get("/export/dpi")} DPI` : "VECTOR",
    copies && `${copies} ${copies === "1" ? "COPY" : "COPIES"}`,
    "100%",
  ].filter(Boolean);
  if (!choice) return null;
  return (
    <div className="shrink-0 border-t border-line bg-panel pb-4">
      <Section title="Export">
        <Choices field={choice} label="Format" />
        <p className="flex justify-between py-2.5 font-mono text-xs text-dim">
          {facts.map((f) => (
            <span key={f}>{f}</span>
          ))}
        </p>
        <Button primary onClick={() => exportSheet()} disabled={busy} className="w-full">
          Export {format}
        </Button>
      </Section>
    </div>
  );
}

const PANES = {
  presets: ["Presets", PresetsPane],
  settings: ["Settings", SettingsPane],
  updates: ["Updates", UpdatesPane],
  about: ["About", AboutPane],
} as const;

export function RightPanel() {
  const { pane, showPane } = useApp();
  const other = pane === "target" ? null : PANES[pane];
  const Body = other?.[1] ?? TargetPane;
  return (
    <>
      {other && (
        <div className="flex line-below h-10 shrink-0 items-center justify-between pr-1.5 pl-4">
          <span className="text-sm font-medium">{other[0]}</span>
          <button
            type="button"
            aria-label={`Close ${other[0]}`}
            onClick={() => showPane("target")}
            className="grid size-7 place-items-center rounded-[4px] hover:bg-raised"
          >
            <X size={16} strokeWidth={1.5} />
          </button>
        </div>
      )}
      <div className="panel-scroll min-h-0 flex-1 pb-3">
        <Body />
      </div>
      <ExportPanel />
    </>
  );
}
