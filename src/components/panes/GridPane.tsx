import { useActions, useApp } from "../../lib/store";
import { Choices, FieldRow, Readout, Row, Stack } from "../fields";
import { Chip, Section } from "../ui";

const SIZE = ["/grid/square", "/grid/divisions"];
const EDGES = ["/grid/extent", "/grid/edge"];

export function GridPane() {
  const { view } = useApp();
  const { act, edit } = useActions();
  const find = (id: string) => view.grid.find((f) => f.id === id);
  const [square, divisions, extent, edge, distance] = [...SIZE, ...EDGES, "/distance"].map(find);
  const lines = view.grid.filter((f) => ![...SIZE, ...EDGES, "/distance"].includes(f.id));
  const small = view.small_square;
  const fitted = edge !== undefined && edge.value !== "cut";
  const many = (n: number) => String(+n.toFixed(2));
  return (
    <>
      <Section title="Squares">
        {square && <FieldRow field={square} />}
        <Row label="Scale to Angle" help="Sets the grid square to an exact angle at your distance.">
          <span className="flex gap-1">
            {view.angle_squares.map((v) => (
              <Chip key={v} className="px-1.5 font-mono" onClick={() => void edit("/grid/square", v)}>
                {v}
              </Chip>
            ))}
          </span>
        </Row>
        {divisions && <FieldRow field={divisions} />}
        <Readout
          label="Small Square"
          help="The size of one small square, and the same as an angle or length at your distance."
          value={small?.[0] ?? "None"}
          same={small?.[1]}
        />
        {distance && <FieldRow field={distance} />}
      </Section>
      <Section title="Fit to Sheet">
        {view.fits.length > 0 && (
          <Stack
            label="Fill the Width"
            help="Changes the square size so that whole squares reach from side to side with nothing cut off."
          >
            <div className="grid grid-cols-2 gap-1.5">
              {view.fits.map(([n, size]) => (
                <button
                  key={n}
                  type="button"
                  aria-pressed={fitted && size === view.square[0]}
                  onClick={() => void act("fit_grid", { across: n })}
                  className="flex h-11 flex-col items-center justify-center rounded-[6px] border border-line transition-colors duration-150 hover:border-edge hover:bg-raised aria-pressed:border-bone aria-pressed:bg-bone aria-pressed:text-ink"
                >
                  <span className="font-mono text-xs/4">{size}</span>
                  <span className="text-[11px]/[14px] opacity-70">{n} Across</span>
                </button>
              ))}
            </div>
          </Stack>
        )}
        {edge && (
          <Stack id={edge.id} label={edge.label} help={edge.help}>
            <Choices field={edge} label={edge.label} />
          </Stack>
        )}
        {extent && <FieldRow field={extent} />}
        <Readout
          label="Squares"
          help="How many squares there are across and down."
          value={`${many(view.squares[0])} \u00d7 ${many(view.squares[1])}`}
        />
      </Section>
      <Section title="Lines">
        {lines.map((f) => (
          <FieldRow key={f.id} field={f} />
        ))}
      </Section>
    </>
  );
}
