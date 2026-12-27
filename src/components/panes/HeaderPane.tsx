import type { Field } from "../../lib/api";
import { useApp } from "../../lib/store";
import { FieldRow } from "../Fields";
import { Section } from "../Controls";

const HEADER = [
  "/sheet/show_title", "/sheet/title", "/sheet/show_distance", "/distance", "/sheet/scale_note",
  "/sheet/small_note", "/sheet/rule_weight",
];
const FOOTER = ["/sheet/scale_bars", "/sheet/footer_note"];

export function HeaderPane() {
  const { view } = useApp();
  // The distance is the grid's own, repeated here because it prints here.
  const all = [...view.sheet, ...view.grid];
  const rows = (ids: string[]) =>
    ids
      .map((id) => all.find((f) => f.id === id))
      .filter((f): f is Field => !!f)
      .map((f) => <FieldRow key={f.id} field={f} />);
  return (
    <>
      <Section title="Header">{rows(HEADER)}</Section>
      <Section title="Footer">{rows(FOOTER)}</Section>
    </>
  );
}
