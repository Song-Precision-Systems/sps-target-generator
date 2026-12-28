import type { Field } from "../../lib/api";
import { useApp } from "../../lib/store";
import { FieldRow } from "../Fields";
import { Section } from "../Controls";

const HEADER = ["/sheet/scale_note", "/sheet/small_note", "/sheet/rule_weight"];
const FOOTER = ["/sheet/scale_bars", "/sheet/footer_note"];

export function HeaderPane() {
  const { view } = useApp();
  const rows = (ids: string[]) =>
    ids
      .map((id) => view.sheet.find((f) => f.id === id))
      .filter((f): f is Field => !!f)
      .map((f) => <FieldRow key={f.id} field={f} />);
  return (
    <>
      <Section title="Header">{rows(HEADER)}</Section>
      <Section title="Footer">{rows(FOOTER)}</Section>
    </>
  );
}
