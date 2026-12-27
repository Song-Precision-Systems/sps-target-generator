import { Button } from "@/components/ui/button";
import { FieldDescription } from "@/components/ui/field";
import { useApp } from "../../lib/store";
import { Choices, FieldRow } from "../fields";
import { Section } from "../parts";

export function ExportPane() {
  const { view, exportSheet, print, busy, format } = useApp();
  const choice = view.export.find((f) => f.id === "/export/format");
  // Crop marks are with the paper.
  const rest = view.export.filter((f) => f !== choice && f.id.startsWith("/export/"));
  return (
    <>
      <Section title="File">
        {choice && (
          <Choices field={choice} label={choice.label} />
        )}
        {rest.map((f) => (
          <FieldRow key={f.id} field={f} />
        ))}
        <div className="flex flex-col gap-2">
          <Button onClick={() => exportSheet()} disabled={busy}>
            Export {format}
          </Button>
          <Button variant="outline" onClick={() => print()} disabled={busy}>
            Print
          </Button>
        </div>
      </Section>
      <Section title="Calibration Sheet">
        <FieldDescription>Print it once to check that your printer is true to size.</FieldDescription>
        <div className="grid grid-cols-2 gap-2">
          <Button variant="outline" onClick={() => exportSheet(true)} disabled={busy}>
            Export
          </Button>
          <Button variant="outline" onClick={() => print(true)} disabled={busy}>
            Print
          </Button>
        </div>
      </Section>
    </>
  );
}
