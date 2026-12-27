import { useApp } from "../../lib/store";
import { Choices, FieldRow } from "../fields";
import { Button, Section } from "../ui";

export function ExportPane() {
  const { view, exportSheet, print, busy, format } = useApp();
  const choice = view.export.find((f) => f.id === "/export/format");
  // Crop marks are with the paper.
  const rest = view.export.filter((f) => f !== choice && f.id.startsWith("/export/"));
  return (
    <>
      <Section title="File">
        {choice && (
          <div className="pb-1.5">
            <Choices field={choice} label={choice.label} />
          </div>
        )}
        {rest.map((f) => (
          <FieldRow key={f.id} field={f} />
        ))}
        <div className="flex flex-col gap-2 pt-3 pb-1">
          <Button primary onClick={() => exportSheet()} disabled={busy}>
            Export {format}
          </Button>
          <Button onClick={() => print()} disabled={busy}>
            Print
          </Button>
        </div>
      </Section>
      <Section title="Calibration Sheet">
        <p className="pb-3 text-[13px] text-dim">Print it once to check that your printer is true to size.</p>
        <div className="grid grid-cols-2 gap-2 pb-1">
          <Button onClick={() => exportSheet(true)} disabled={busy}>
            Export
          </Button>
          <Button onClick={() => print(true)} disabled={busy}>
            Print
          </Button>
        </div>
      </Section>
    </>
  );
}
