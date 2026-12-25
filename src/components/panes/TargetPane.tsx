import { ChevronDown, GripVertical } from "lucide-react";
import { memo, useId, useMemo, useState } from "react";
import type { ReactNode } from "react";
import cartridges from "../../../crates/sps_core/assets/data/cartridges.json";
import type { CardRow, Field } from "../../lib/api";
import { cn } from "../../lib/cn";
import { useActions, useApp } from "../../lib/store";
import { FieldList, FieldRow, Row, TextValue } from "../fields";
import { Checkbox, Chip, Info, Section, Select } from "../ui";

const tiling = (f: Field) => f.id.startsWith("/tile/");

/** Tick boxes that can be dragged, or moved with Alt and the arrow keys. */
const CardChecks = memo(function CardChecks({ rows }: { rows: CardRow[] }) {
  const { edit, act } = useActions();
  const [held, setHeld] = useState<string | null>(null);
  const [over, setOver] = useState<string | null>(null);
  const move = (from: string, to?: string) =>
    to && to !== from && void act("reorder", { from, to });
  return (
    <div className="grid grid-cols-[repeat(2,minmax(max-content,1fr))] gap-x-2">
      {rows.map((r, i) => {
        const fixed = r.key === "notes"; // always prints last
        return (
          <div
            key={r.key}
            draggable={!fixed}
            onDragStart={(e) => {
              e.dataTransfer.effectAllowed = "move";
              // Not plain text, or it could be dropped into a text box.
              e.dataTransfer.setData("application/x-sps-field", r.key);
              setHeld(r.key);
            }}
            onDragEnd={() => (setHeld(null), setOver(null))}
            onDragOver={(e) => {
              if (!held || fixed) return;
              e.preventDefault();
              setOver(r.key);
            }}
            onDrop={(e) => {
              e.preventDefault();
              if (held) move(held, r.key);
            }}
            onKeyDown={(e) => {
              if (fixed || !e.altKey) return;
              const to = e.key === "ArrowUp" ? rows[i - 1] : e.key === "ArrowDown" ? rows[i + 1] : null;
              if (!to || to.key === "notes") return;
              e.preventDefault();
              move(r.key, to.key);
            }}
            className={cn(
              "group relative flex h-8 items-center gap-1.5 rounded-[4px]",
              held === r.key && "opacity-50",
              held && over === r.key && held !== r.key && "bg-raised",
            )}
          >
            <Checkbox
              label={r.label}
              checked={r.on}
              onChange={(on) => void edit(`/card/fields/${r.index}/on`, String(on))}
            />
            <Info label={r.label} text={r.help} />
            {!fixed && (
              <GripVertical
                aria-hidden
                size={12}
                className="absolute -left-2.5 text-mute opacity-0 group-hover:opacity-100"
              />
            )}
          </div>
        );
      })}
    </div>
  );
});

const CARTRIDGES = (
  <datalist id="cartridges">
    {cartridges.map((c) => (
      <option key={c} value={c} />
    ))}
  </datalist>
);

function Fold({ title, aside, children }: { title: string; aside?: string; children: ReactNode }) {
  const [open, setOpen] = useState(false);
  return (
    <div className="mt-2 rounded-[6px] first:mt-0 border border-line">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="flex h-10 w-full items-center gap-2 px-3 text-left text-[13px] font-medium text-fg"
      >
        <ChevronDown
          size={14}
          className={cn("text-dim transition-transform duration-150", !open && "-rotate-90")}
        />
        <span className="flex-1">{title}</span>
        {aside && <span className="font-mono text-xs font-normal text-dim">{aside}</span>}
      </button>
      {open && <div className="border-t border-line px-3 py-1 [&>*:last-child]:border-0">{children}</div>}
    </div>
  );
}

/** What the user types here prints in the box; empty boxes are for a pen. */
const FillIn = memo(function FillIn({ rows }: { rows: CardRow[] }) {
  const id = useId();
  const on = rows.filter((r) => r.on);
  return (
    <Fold title="Fill In">
      {CARTRIDGES}
      {on.map((r) => (
          <Row key={r.key} label={r.label} help={r.help} htmlFor={id + r.key}>
            <TextValue
              htmlId={id + r.key}
              id={`/card/fields/${r.index}/value`}
              label={r.label}
              value={r.value}
              list={r.key === "cartridge" ? "cartridges" : undefined}
              placeholder="Blank"
            />
          </Row>
        ))}
    </Fold>
  );
});

/** Moving and sizing targets one by one. */
function Placing() {
  const { view } = useApp();
  const { act } = useActions();
  const id = useId();
  const { hand } = view;
  if (!hand) return null;
  const { picked, total } = hand;
  return (
    <Section title="Layout">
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
          <div className="grid grid-cols-2 gap-2 pt-2.5 pb-1">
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

/** The open target: its options, data card and sheet. */
export function TargetPane() {
  const { view } = useApp();
  const all = view.card_fields;
  const basic = useMemo(() => all.filter((r) => !r.reloading), [all]);
  const loads = useMemo(() => all.filter((r) => r.reloading), [all]);
  const tiled = view.sheet.find((f) => f.id === "/tile/on")?.value === "true";
  return (
    <>
      <Placing key={view.style} />
      <Section title={`${view.title} Options`}>
        <FieldList key={view.style} fields={view.options} />
      </Section>
      <Section title="Data Card">
        <CardChecks rows={basic} />
        <Fold title="Reloading Data">
          <CardChecks rows={loads} />
        </Fold>
        <FillIn rows={view.card_fields} />
        <Fold title="Card Style">
          {view.card.map((f) => (
            <FieldRow key={f.id} field={f} />
          ))}
        </Fold>
      </Section>
      <Section title="Sheet">
        <Fold title="Header and Footer">
          {view.sheet.filter((f) => !tiling(f)).map((f) => (
            <FieldRow key={f.id} field={f} />
          ))}
        </Fold>
        <Fold title="Tiling" aside={tiled ? "On" : "Off"}>
          {view.sheet.filter(tiling).map((f) => (
            <FieldRow key={f.id} field={f} />
          ))}
        </Fold>
        <Fold title="Export Options">
          {view.export
            .filter((f) => f.id !== "/export/format")
            .map((f) => (
              <FieldRow key={f.id} field={f} />
            ))}
        </Fold>
      </Section>
    </>
  );
}
