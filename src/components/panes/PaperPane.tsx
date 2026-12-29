import { useApp } from "../../lib/store";
import { FieldRow, Readout } from "../Fields";
import { Section } from "../Controls";

export function PaperPane() {
  const { view } = useApp();
  const { tiles } = view;
  const crop = view.export.filter((f) => f.id === "/sheet/crop_marks");
  return (
    <>
      <Section title="Sheet">
        {[...view.paper, ...crop].map((f) => (
          <FieldRow key={f.id} field={f} />
        ))}
      </Section>
      <Section title="Tiling">
        {view.sheet
          .filter((f) => f.id.startsWith("/tile/"))
          .map((f) => (
            <FieldRow key={f.id} field={f} />
          ))}
        {tiles && (
          <Readout
            label="Sheets"
            help="Sheets across and down. Where two meet, trim the edge of one and lay it over the other until the marks line up."
            value={`${tiles.across} × ${tiles.down}`}
            same={String(tiles.across * tiles.down)}
          />
        )}
      </Section>
    </>
  );
}
