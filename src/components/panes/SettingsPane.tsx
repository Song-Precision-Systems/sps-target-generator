import { useId, useState } from "react";
import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { FieldDescription } from "@/components/ui/field";
import { Switch } from "@/components/ui/switch";
import { useApp } from "../../lib/store";
import { Row, Stack } from "../Fields";
import { Section, Segmented } from "../Controls";

export function SettingsPane() {
  const { view, act, checkUpdate, open } = useApp();
  const id = useId();
  const rulers = useId();
  const swap = useId();
  const light = useId();
  const [asking, setAsking] = useState<boolean | null>(null);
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
          narrow
        >
          <Switch
            id={rulers}
            aria-label="Rulers"
            checked={view.app.rulers}
            onCheckedChange={(on) => void act("app_setting", { key: "rulers", value: String(on) })}
          />
        </Row>
      </Section>
      <Section title="Window">
        <Row label="Light Mode" help="Switches the app to light colors. The sheet stays the same." htmlFor={light} narrow>
          <Switch
            id={light}
            aria-label="Light Mode"
            checked={view.app.light_mode}
            onCheckedChange={(on) => void act("app_setting", { key: "light_mode", value: String(on) })}
          />
        </Row>
        <Row
          label="Swap Side Bars"
          help="Puts the left bar on the right and the right bar on the left."
          htmlFor={swap}
          narrow
        >
          <Switch
            id={swap}
            aria-label="Swap Side Bars"
            checked={view.app.swap_bars}
            onCheckedChange={(on) => void act("app_setting", { key: "swap_bars", value: String(on) })}
          />
        </Row>
      </Section>
      <Section title="Updates">
        <Row label="Check Automatically" help="Looks for a new version when the app starts and once a day." htmlFor={id} narrow>
          <Switch
            id={id}
            aria-label="Check Automatically"
            checked={view.app.auto_check}
            onCheckedChange={(on) => void act("app_setting", { key: "auto_check", value: String(on) })}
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
        <Button variant="outline" onClick={() => (open("updates"), checkUpdate())}>
          Check for Updates
        </Button>
      </Section>
      <Section title="Reset">
        {asking ? (
          <>
            <FieldDescription>The open target resets too. Presets stay.</FieldDescription>
            <div
              className="grid grid-cols-2 gap-2"
              onKeyDown={(e) => {
                if (e.key !== "Escape") return;
                e.stopPropagation();
                setAsking(false);
              }}
            >
              <Button onClick={() => void reset()}>Reset</Button>
              <Button variant="outline" autoFocus onClick={() => setAsking(false)}>Cancel</Button>
            </div>
          </>
        ) : (
          <Button variant="outline" autoFocus={asking === false} onClick={() => setAsking(true)}>
            Reset Settings to Default
          </Button>
        )}
      </Section>
    </>
  );
}
