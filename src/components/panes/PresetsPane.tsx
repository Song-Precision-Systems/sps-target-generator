import { useEffect, useRef, useState } from "react";
import type { ReactNode } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { FieldDescription } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Item, ItemActions, ItemContent, ItemTitle } from "@/components/ui/item";
import { useApp } from "../../lib/store";
import { Section } from "../parts";

/** One preset, with what can be done to it underneath. */
function Entry({ name, children }: { name?: string; children: ReactNode }) {
  return (
    <Item variant="outline" size="xs">
      {name && (
        <ItemContent className="basis-full">
          <ItemTitle>{name}</ItemTitle>
        </ItemContent>
      )}
      <ItemActions className="w-full gap-1">{children}</ItemActions>
    </Item>
  );
}

/** A small button for one thing to do to a preset. */
const Do = ({ name, go }: { name: string; go: () => void }) => (
  <Button variant="outline" size="sm" onClick={go}>
    {name}
  </Button>
);

/** Save the open target, or bring back a saved one. */
export function PresetsPane() {
  const { view, act, loadPreset, calls } = useApp();
  const [name, setName] = useState("");
  const [renaming, setRenaming] = useState<string | null>(null);
  const [removing, setRemoving] = useState<string | null>(null);
  const box = useRef<HTMLInputElement>(null);
  const key = name.trim().toLowerCase();
  const taken = view.presets.some((p) => p.toLowerCase() === key);
  // Each time Presets is asked for, not only the first.
  useEffect(() => box.current?.focus(), [calls]);
  const copy = async (p: string) => {
    if (await act("copy_preset", { name: p })) toast(`Duplicated ${p}`);
  };
  const save = async () => {
    if (await act("save_preset", { name })) {
      toast(`Saved ${name.trim()}`);
      setName("");
    }
  };
  return (
    <>
      <Section title="Save Preset">
        <form className="flex gap-2" onSubmit={(e) => (e.preventDefault(), void save())}>
          <Input
            ref={box}
            aria-label="Preset name"
            placeholder="Name"
            value={name}
            onChange={(e) => setName(e.target.value)}
          />
          <Button type="submit" className="w-18">
            {taken ? "Replace" : "Save"}
          </Button>
        </form>
      </Section>
      <Section title="Your Presets">
        {view.presets.length === 0 && <FieldDescription>None Saved</FieldDescription>}
        {view.presets.map((p) =>
          renaming === p ? (
            <Entry key={p}>
              <form
                className="flex w-full items-center gap-1"
                onKeyDown={(e) => {
                  if (e.key !== "Escape") return;
                  e.stopPropagation();
                  setRenaming(null);
                }}
                onSubmit={async (e) => {
                  e.preventDefault();
                  const to = String(new FormData(e.currentTarget).get("to"));
                  if (await act("rename_preset", { from: p, to })) setRenaming(null);
                }}
              >
                <Input name="to" autoFocus aria-label="New name" defaultValue={p} />
                <Button type="submit">Save</Button>
                <Button type="button" variant="outline" onClick={() => setRenaming(null)}>
                  Cancel
                </Button>
              </form>
            </Entry>
          ) : removing === p ? (
            <Entry key={p} name={p}>
              <Button
                variant="destructive"
                size="sm"
                onClick={() => (setRemoving(null), void act("delete_preset", { name: p }))}
              >
                Delete Preset
              </Button>
              <Do name="Keep" go={() => setRemoving(null)} />
            </Entry>
          ) : (
            <Entry key={p} name={p}>
              <Do name="Load" go={() => void loadPreset(p)} />
              <Do name="Duplicate" go={() => void copy(p)} />
              <Do name="Rename" go={() => setRenaming(p)} />
              <Do name="Delete" go={() => setRemoving(p)} />
            </Entry>
          ),
        )}
      </Section>
      <Section title="Built In">
        {view.built_in.map((p) => (
          <Entry key={p} name={p}>
            <Do name="Load" go={() => void loadPreset(p)} />
            <Do name="Duplicate" go={() => void copy(p)} />
          </Entry>
        ))}
      </Section>
    </>
  );
}
