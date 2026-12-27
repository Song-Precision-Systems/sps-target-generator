import { useId, useState } from "react";
import { useActions, useApp } from "../../lib/store";
import { Choices, Readout, Row, Stack } from "../fields";
import { Section } from "../ui";

/** One size in every unit at the open target's distance. */
function Converter() {
  const { view } = useApp();
  const { run } = useActions();
  const id = useId();
  // What is being typed. Null = show the size itself.
  const [draft, setDraft] = useState<string | null>(null);
  const [error, setError] = useState("");
  const [size, rows] = view.converter;
  return (
    <Section title="Conversions">
      <Row
        label={`Size at ${view.distance}`}
        help="Type a size, such as 1 in, 25 mm, 1 MOA or 0.1 MIL, to see it in every unit at your distance."
        error={error}
        htmlFor={id}
      >
        <input
          id={id}
          value={draft ?? size}
          aria-invalid={!!error}
          spellCheck={false}
          autoComplete="off"
          onFocus={(e) => e.target.select()}
          onChange={(e) => {
            const text = e.target.value;
            setDraft(text);
            void run("convert", { text }).then((e) => setError(text.trim() ? (e ?? "") : ""));
          }}
          onBlur={() => {
            setDraft(null);
            setError("");
          }}
          onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
          className="-mr-1.5 h-7 min-w-0 flex-1 rounded-[4px] bg-raised px-1.5 text-right font-mono text-[13px] text-ellipsis text-fg focus-visible:outline-offset-0"
        />
      </Row>
      {rows.map((r) => (
        <Readout key={r.label} label={r.label} help={r.help} value={r.value} />
      ))}
    </Section>
  );
}

export function UnitsPane() {
  const { view } = useApp();
  return (
    <>
      <Section title="Units">
        {view.units.map((f) => (
          <Stack key={f.id} id={f.id} label={f.label} help={f.help}>
            <Choices field={f} label={f.label} />
          </Stack>
        ))}
      </Section>
      <Converter />
    </>
  );
}
