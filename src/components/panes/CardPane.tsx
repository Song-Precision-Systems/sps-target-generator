import { cn } from "cn";
import { GripVertical } from "lucide-react";
import { memo, useMemo, useState } from "react";
import cartridges from "../../../crates/sps_core/assets/data/cartridges.json";
import type { CardRow } from "../../lib/api";
import { useActions, useApp, useSpot } from "../../lib/store";
import { FieldRow, TextValue } from "../Fields";
import { Check, Info, Section } from "../Controls";

const CARTRIDGES = (
  <datalist id="cartridges">
    {cartridges.map((c) => (
      <option key={c} value={c} />
    ))}
  </datalist>
);

interface Drag {
  held: string | null;
  over: string | null;
  hold: (key: string | null) => void;
  reach: (key: string | null) => void;
  move: (from: string, to?: string) => void;
}

/** Ticked = printed. What is typed prints in the box; blank ones are for a pen. */
const Item = memo(function Item({ r, before, after, drag }: {
  r: CardRow;
  before?: string;
  after?: string;
  drag: Drag;
}) {
  const { edit } = useActions();
  const { held, over, hold, reach, move } = drag;
  const value = `/card/fields/${r.index}/value`;
  const spot = useSpot<HTMLDivElement>(value);
  const fixed = r.key === "notes"; // always prints last
  return (
    <div
      ref={spot}
      onDragOver={(e) => {
        if (!held || fixed) return;
        e.preventDefault();
        reach(r.key);
      }}
      onDrop={(e) => {
        e.preventDefault();
        if (held) move(held, r.key);
      }}
      className={cn(
        "group relative -mx-2 -my-1 flex h-9 items-center justify-between gap-2 rounded-md px-2",
        held === r.key && "opacity-50",
        held && over === r.key && held !== r.key && "bg-muted",
      )}
    >
      <span
        draggable={!fixed}
        onDragStart={(e) => {
          e.dataTransfer.effectAllowed = "move";
          // Not plain text, or it could be dropped into a text box.
          e.dataTransfer.setData("application/x-sps-field", r.key);
          hold(r.key);
        }}
        onDragEnd={() => (hold(null), reach(null))}
        onKeyDown={(e) => {
          if (fixed || !e.altKey) return;
          const to = e.key === "ArrowUp" ? before : e.key === "ArrowDown" ? after : undefined;
          if (!to || to === "notes") return;
          e.preventDefault();
          move(r.key, to);
        }}
        className="flex h-full shrink-0 items-center gap-0.5"
      >
        {!fixed && (
          <GripVertical
            aria-hidden
            size={12}
            className="absolute -left-1 text-muted-foreground opacity-0 group-hover:opacity-100"
          />
        )}
        <Check
          label={r.label}
          checked={r.on}
          onChange={(on) => void edit(`/card/fields/${r.index}/on`, String(on))}
        />
        <Info label={r.label} text={r.help} />
      </span>
      {r.on && (
        <div className="flex w-35 shrink-0">
          <TextValue
            id={value}
            label={`${r.label} Text`}
            value={r.value}
            list={r.key === "cartridge" ? "cartridges" : undefined}
            placeholder="Blank"
          />
        </div>
      )}
    </div>
  );
});

/** Rows that can be dragged, or moved with Alt and the arrow keys. */
function Items({ rows }: { rows: CardRow[] }) {
  const { act } = useActions();
  const [held, hold] = useState<string | null>(null);
  const [over, reach] = useState<string | null>(null);
  const drag = useMemo<Drag>(
    () => ({
      held,
      over,
      hold,
      reach,
      move: (from, to) => to && to !== from && void act("reorder", { from, to }),
    }),
    [held, over, act],
  );
  return rows.map((r, i) => (
    <Item key={r.key} r={r} before={rows[i - 1]?.key} after={rows[i + 1]?.key} drag={drag} />
  ));
}

export function CardPane() {
  const { view } = useApp();
  const all = view.card_fields;
  const basic = useMemo(() => all.filter((r) => !r.reloading), [all]);
  const loads = useMemo(() => all.filter((r) => r.reloading), [all]);
  const [on, ...style] = view.card;
  return (
    <>
      {CARTRIDGES}
      <Section>{on && <FieldRow field={on} />}</Section>
      <Section title="Details">
        <Items rows={basic} />
      </Section>
      <Section title="Reloading Data">
        <Items rows={loads} />
      </Section>
      <Section title="Style">
        {style.map((f) => (
          <FieldRow key={f.id} field={f} />
        ))}
      </Section>
    </>
  );
}
