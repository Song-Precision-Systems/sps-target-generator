import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { useApp } from "../../lib/store";
import { Button, Chip, Section } from "../ui";

/** Save the open target, or bring back a saved one. */
export function PresetsPane() {
  const { view, act, loadPreset, paneCalls } = useApp();
  const [name, setName] = useState("");
  const [renaming, setRenaming] = useState<string | null>(null);
  const [removing, setRemoving] = useState<string | null>(null);
  const box = useRef<HTMLInputElement>(null);
  const key = name.trim().toLowerCase();
  const taken = view.presets.some((p) => p.toLowerCase() === key);
  // Each time Presets is asked for, not only the first.
  useEffect(() => box.current?.focus(), [paneCalls]);
  const copy = async (p: string) => {
    if (await act("copy_preset", { name: p })) toast(`Duplicated ${p}`);
  };
  const field =
    "h-8 min-w-0 flex-1 rounded-[4px] border border-line bg-raised px-2.5 text-[13px] text-fg placeholder:text-mute";
  const save = async () => {
    if (await act("save_preset", { name })) {
      toast(`Saved ${name.trim()}`);
      setName("");
    }
  };
  return (
    <>
      <Section title="Save Preset">
        <form className="flex gap-2 pb-1" onSubmit={(e) => (e.preventDefault(), void save())}>
          <input
            ref={box}
            aria-label="Preset name"
            placeholder="Name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            className={field}
          />
          <Button primary type="submit" className="h-8 w-24 px-0">
            {taken ? "Replace" : "Save"}
          </Button>
        </form>
      </Section>
      <Section title="Your Presets">
        {view.presets.length === 0 && <p className="text-[13px] text-dim">None Saved</p>}
        {view.presets.map((p) => (
          <div key={p} className="border-b border-line py-2">
            {renaming === p ? (
              <form
                className="flex items-center gap-1.5"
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
                <input name="to" autoFocus aria-label="New name" defaultValue={p} className={field} />
                <Chip type="submit">Save</Chip>
                <Chip onClick={() => setRenaming(null)}>Cancel</Chip>
              </form>
            ) : (
              <>
                <p className="mb-1.5 truncate text-[13px] text-fg">{p}</p>
                {removing === p ? (
                  <span className="flex gap-1.5">
                    <Chip onClick={() => (setRemoving(null), void act("delete_preset", { name: p }))}>
                      Delete Preset
                    </Chip>
                    <Chip onClick={() => setRemoving(null)}>Keep</Chip>
                  </span>
                ) : (
                  <span className="flex gap-1.5">
                    <Chip onClick={() => void loadPreset(p)}>Load</Chip>
                    <Chip onClick={() => void copy(p)}>Duplicate</Chip>
                    <Chip onClick={() => setRenaming(p)}>Rename</Chip>
                    <Chip onClick={() => setRemoving(p)}>Delete</Chip>
                  </span>
                )}
              </>
            )}
          </div>
        ))}
      </Section>
      <Section title="Built In">
        {view.built_in.map((p) => (
          <div key={p} className="border-b border-line py-2">
            <p className="mb-1.5 truncate text-[13px] text-fg">{p}</p>
            <span className="flex gap-1.5">
              <Chip onClick={() => void loadPreset(p)}>Load</Chip>
              <Chip onClick={() => void copy(p)}>Duplicate</Chip>
            </span>
          </div>
        ))}
      </Section>
    </>
  );
}
