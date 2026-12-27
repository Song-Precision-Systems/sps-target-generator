import { Button } from "@/components/ui/button";
import { FieldDescription } from "@/components/ui/field";
import { useApp } from "../../lib/store";
import { Section } from "../Controls";

export function UpdatesPane() {
  const { view, update, close, installing, checkUpdate, installUpdate } = useApp();
  const text = {
    checking: "Checking for updates.",
    latest: `v${view.version} is the latest version.`,
    offline: "Could not check for updates. The app works offline.",
    off: "Automatic checks are off.",
    unset: "This build does not check for updates.",
    ready: "",
  }[update.state];
  return (
    <Section>
      {update.state === "ready" ? (
        <>
          <p className="tabular-nums">
            v{view.version} to v{update.version}
          </p>
          {update.notes && (
            <FieldDescription className="whitespace-pre-wrap select-text">{update.notes}</FieldDescription>
          )}
          <div className="flex flex-col gap-2">
            <Button onClick={() => installUpdate()} disabled={installing}>
              {installing ? "Downloading" : "Install and Restart"}
            </Button>
            <Button variant="outline" onClick={() => close("right")} disabled={installing}>
              Later
            </Button>
          </div>
        </>
      ) : (
        <>
          <FieldDescription role="status">{text}</FieldDescription>
          {update.state !== "unset" && (
            <Button variant="outline" onClick={() => checkUpdate()} disabled={update.state === "checking"}>
              Check for Updates
            </Button>
          )}
        </>
      )}
    </Section>
  );
}
