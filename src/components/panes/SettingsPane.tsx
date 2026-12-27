import { useId, useState } from "react";
import { toast } from "sonner";
import { useApp } from "../../lib/store";
import { Row, Stack } from "../fields";
import { Button, Section, Segmented, Switch } from "../ui";

export function SettingsPane() {
  const { view, act, checkUpdate, open } = useApp();
  const id = useId();
  const rulers = useId();
  const [asking, setAsking] = useState(false);
  const reset = async () => {
    setAsking(false);
    if (await act("reset")) toast("Settings Reset");
  };
  return (
    <>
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
        <Stack
          label="Channel"
          help="Stable gets finished versions. Beta gets new features sooner, with more rough edges."
        >
          <Segmented
            label="Channel"
            value={view.app.channel}
            options={[["stable", "Stable"], ["beta", "Beta"]]}
            onChange={(value) => void act("app_setting", { key: "channel", value })}
          />
        </Stack>
        <Button className="mt-1 w-full" onClick={() => (open("updates"), checkUpdate())}>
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
