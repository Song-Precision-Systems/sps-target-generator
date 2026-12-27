import { useEffect, useRef, useState } from "react";
import type { KeyboardEvent, ReactNode } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { FieldDescription } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Item, ItemActions, ItemContent, ItemTitle } from "@/components/ui/item";
import { useApp } from "../../lib/store";
import { Section } from "../Controls";

/** One preset, with what can be done to it underneath. */
function Entry({ name, children }: { name: string; children: ReactNode }) {
  return (
    <Item variant="outline" size="xs">
      <ItemContent className="min-w-0 basis-full">
        <ItemTitle className="block w-full truncate leading-4">{name}</ItemTitle>
      </ItemContent>
      <ItemActions className="grid w-full auto-cols-fr grid-flow-col gap-1">{children}</ItemActions>
    </Item>
  );
}

/** A small button for one thing to do to a preset. */
const Do = ({ name, go, focus }: { name: string; go: () => void; focus?: boolean }) => (
  <Button variant="outline" size="sm" className="min-w-0 px-0 text-[0.6875rem]" autoFocus={focus} onClick={go}>
    {name}
  </Button>
);

interface Question {
  about: string;
  to: "rename" | "delete";
}

/** Save the open target, or bring back a saved one. */
export function PresetsPane() {
  const { view, act, presetCalls } = useApp();
  const [name, setName] = useState("");
  /** What is being asked about a preset. */
  const [asking, setAsking] = useState<Question | null>(null);
  /** The last one, so that the keyboard goes back to its button. */
  const [asked, setAsked] = useState<Question | null>(null);
  const cancel = () => (setAsked(asking), setAsking(null));
  const escape = (e: KeyboardEvent) => {
    if (e.key !== "Escape") return;
    e.stopPropagation();
    cancel();
  };
  const box = useRef<HTMLInputElement>(null);
  const key = name.trim().toLowerCase();
  const taken = view.presets.some((p) => p.toLowerCase() === key);
  // Each time Presets is asked for, but not when the app starts with it open.
  useEffect(() => {
    if (presetCalls) box.current?.focus();
  }, [presetCalls]);
  const copy = async (p: string) => {
    if (await act("copy_preset", { name: p })) toast(`Duplicated ${p}`);
  };
  const load = (p: string) => void act("load_preset", { name: p });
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
            spellCheck={false}
            autoComplete="off"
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
        {view.presets.map((p) => {
          const question = asking?.about === p ? asking.to : null;
          const back = asked?.about === p ? asked.to : null;
          return (
            <Entry key={p} name={p}>
              {question === "rename" ? (
                <form
                  className="flex w-full items-center gap-1"
                  onKeyDown={escape}
                  onSubmit={async (e) => {
                    e.preventDefault();
                    const to = String(new FormData(e.currentTarget).get("to"));
                    if (await act("rename_preset", { from: p, to })) cancel();
                  }}
                >
                  <Input
                    name="to"
                    autoFocus
                    aria-label="New name"
                    defaultValue={p}
                    spellCheck={false}
                    autoComplete="off"
                    onFocus={(e) => e.target.select()}
                    className="h-6"
                  />
                  <Button type="submit" size="sm">
                    Save
                  </Button>
                  <Button type="button" variant="outline" size="sm" onClick={cancel}>
                    Cancel
                  </Button>
                </form>
              ) : question === "delete" ? (
                <div className="grid w-full grid-cols-2 gap-1" onKeyDown={escape}>
                  <Button
                    variant="destructive"
                    size="sm"
                    onClick={() => (setAsking(null), void act("delete_preset", { name: p }))}
                  >
                    Delete Preset
                  </Button>
                  <Do name="Cancel" focus go={cancel} />
                </div>
              ) : (
                <>
                  <Do name="Load" go={() => load(p)} />
                  <Do name="Duplicate" go={() => void copy(p)} />
                  <Do name="Rename" focus={back === "rename"} go={() => setAsking({ about: p, to: "rename" })} />
                  <Do name="Delete" focus={back === "delete"} go={() => setAsking({ about: p, to: "delete" })} />
                </>
              )}
            </Entry>
          );
        })}
      </Section>
      <Section title="Built In">
        {view.built_in.map((p) => (
          <Entry key={p} name={p}>
            <Do name="Load" go={() => load(p)} />
            <Do name="Duplicate" go={() => void copy(p)} />
          </Entry>
        ))}
      </Section>
    </>
  );
}
