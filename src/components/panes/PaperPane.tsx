import { useApp } from "../../lib/store";
import { FieldRow } from "../fields";
import { Section } from "../ui";

export function PaperPane() {
  const { view } = useApp();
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
      </Section>
    </>
  );
}
