import { useId, useState } from "react";
import { toast } from "sonner";
import { useApp } from "../../lib/store";
import { FieldRow, Row } from "../fields";
import { Button, Info, Section, Segmented, Switch } from "../ui";

export function SettingsPane() {
  const { view, act, checkUpdate, showPane } = useApp();
  const id = useId();
  const rulers = useId();
  const [asking, setAsking] = useState(false);
  const reset = async () => {
    setAsking(false);
    if (await act("reset")) toast("Settings Reset");
  };
  return (
    <>
      <Section title="Export">
        {view.export.map((f) => (
          <FieldRow key={f.id} field={f} />
        ))}
      </Section>
      <Section title="Preview">
        <Row
          label="Rulers"
          help="Shows rulers along the edges of the sheet on screen. They never print."
          htmlFor={rulers}
        >
          <Switch
            id={rulers}
            label="Rulers"
            on={view.app.rulers}
            onChange={(on) => void act("app_setting", { key: "rulers", value: String(on) })}
          />
        </Row>
      </Section>
      <Section title="Updates">
        <Row label="Check Automatically" help="Looks for a new version when the app starts." htmlFor={id}>
          <Switch
            id={id}
            label="Check Automatically"
            on={view.app.auto_check}
            onChange={(on) => void act("app_setting", { key: "auto_check", value: String(on) })}
          />
        </Row>
        <div className="py-2.5">
          <div className="mb-1 flex items-center gap-1.5">
            <p className="text-[13px] text-dim">Channel</p>
            <Info label="Channel" text="Stable gets finished versions. Beta gets new features sooner, with more rough edges." />
          </div>
          <Segmented
            label="Channel"
            value={view.app.channel}
            options={[["stable", "Stable"], ["beta", "Beta"]]}
            onChange={(value) => void act("app_setting", { key: "channel", value })}
          />
        </div>
        <Button className="w-full" onClick={() => (showPane("updates"), checkUpdate())}>
          Check for Updates
        </Button>
      </Section>
      <Section title="Reset">
        {asking ? (
          <>
            <p className="mb-2.5 text-[13px] text-dim">The open target resets too. Presets stay.</p>
            <div className="grid grid-cols-2 gap-2">
              <Button primary onClick={() => void reset()}>Reset</Button>
              <Button onClick={() => setAsking(false)}>Cancel</Button>
            </div>
          </>
        ) : (
          <Button className="w-full" onClick={() => setAsking(true)}>
            Reset Settings to Default
          </Button>
        )}
      </Section>
    </>
  );
}
