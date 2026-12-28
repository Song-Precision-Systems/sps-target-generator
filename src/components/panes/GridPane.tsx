import { useRef } from "react";
import { Button } from "@/components/ui/button";
import { Toggle } from "@/components/ui/toggle";
import type { View } from "../../lib/api";
import { useActions, useApp } from "../../lib/store";
import { Choices, FieldRow, Readout, Row, Stack } from "../Fields";
import { Section } from "../Controls";

const SIZE = ["/grid/square", "/grid/divisions"];
const EDGES = ["/grid/extent", "/grid/edge"];

/** The sizes to choose from. They stay where they are while one of them is in
    use, or pressing one over and over would go on to ever smaller squares. */
function useFits(view: View) {
  const shown = useRef(view.fits);
  const now = new Map(view.fits);
  const same = shown.current.filter(([n, size]) => now.get(n) === size);
  const other = shown.current.some(([n, size]) => now.has(n) && now.get(n) !== size);
  if (other || !same.some(([, size]) => size === view.square[0])) shown.current = view.fits;
  return shown.current;
}

export function GridPane() {
  const { view } = useApp();
  const fits = useFits(view);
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
          <span className="grid w-full grid-cols-2 gap-1">
            {view.angle_squares.map((v) => (
              <Button key={v} variant="outline" className="px-1 tabular-nums" onClick={() => void edit("/grid/square", v)}>
                {v}
              </Button>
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
        {fits.length > 0 && (
          <Stack
            label="Fill the Width"
            help="Changes the square size so that whole squares reach from side to side with nothing cut off."
          >
            <div className="grid grid-cols-2 gap-2">
              {fits.map(([n, size]) => (
                <Toggle
                  key={n}
                  variant="outline"
                  pressed={fitted && size === view.square[0]}
                  onClick={() => void act("fit_grid", { across: n })}
                  className="h-11 flex-col gap-0 tabular-nums"
                >
                  <span className="text-xs/4">{size}</span>
                  <span className="text-[0.6875rem]/4 font-normal opacity-70">{n} Across</span>
                </Toggle>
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
