import { useId } from "react";
import { TEXT_AND_INK } from "../../lib/sections";
import { useActions, useApp } from "../../lib/store";
import { FieldRow, Row } from "../fields";
import { Chip, Section, Select } from "../ui";

const PLACE = ["/layout/snap", "/layout/auto_centre", "/layout/offset_x", "/layout/offset_y"];

/** Moving and sizing targets one by one. */
function Placing() {
  const { view } = useApp();
  const { act } = useActions();
  const id = useId();
  const { hand } = view;
  if (!hand) return null;
  const { picked, total } = hand;
  return (
    <Section title="One by One">
      <FieldRow field={hand.custom} />
      {total > 0 && (
        <>
          <Row
            label="Target"
            help="The target these settings are for. You can also click one on the sheet."
            htmlFor={id}
          >
            <Select
              id={id}
              label="Target"
              value={String(picked)}
              options={Array.from({ length: total }, (_, i) => [String(i), `${i + 1} of ${total}`])}
              onChange={(v) => void act("pick_target", { target: Number(v) })}
            />
          </Row>
          {hand.fields.map((f) => (
            <FieldRow key={f.id} field={f} />
          ))}
          <div className="grid grid-cols-2 gap-2 pt-2 pb-1">
            <Chip onClick={() => void act("add_target")}>Add Target</Chip>
            <Chip disabled={total < 2} onClick={() => void act("remove_target")}>
              Remove Target
            </Chip>
          </div>
        </>
      )}
    </Section>
  );
}

export function LayoutPane() {
  const { view } = useApp();
  const { goTo } = useActions();
  const all = view.options.filter((f) => f.id.startsWith("/layout/") && !TEXT_AND_INK.includes(f.id));
  const place = all.filter((f) => PLACE.includes(f.id));
  const spread = all.filter((f) => !PLACE.includes(f.id));
  const rows = (fields: typeof all) => fields.map((f) => <FieldRow key={f.id} field={f} />);
  if (all.length === 0 && !view.hand) {
    return (
      <Section>
        <p className="pb-3 text-[13px] text-dim">One grid fills the sheet. For several, set Area to Per Target.</p>
        <Chip onClick={() => goTo("/grid/extent")}>Show Area</Chip>
      </Section>
    );
  }
  return (
    <>
      {spread.length > 0 && <Section title="Rows and Columns">{rows(spread)}</Section>}
      {place.length > 0 && <Section title="Position">{rows(place)}</Section>}
      <Placing key={view.style} />
    </>
  );
}
