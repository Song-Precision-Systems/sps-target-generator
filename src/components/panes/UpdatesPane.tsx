import { useApp } from "../../lib/store";
import { Button } from "../ui";

export function UpdatesPane() {
  const { view, update, showPane, installing, checkUpdate, installUpdate } = useApp();
  const text = {
    checking: "Checking for updates.",
    latest: `v${view.version} is the latest version.`,
    offline: "Could not check for updates. The app works offline.",
    off: "Automatic checks are off.",
    unset: "This build does not check for updates.",
    ready: "",
  }[update.state];
  return (
    <div className="p-4">
      {update.state === "ready" ? (
        <>
          <p className="font-mono text-[13px]">
            v{view.version} to v{update.version}
          </p>
          <p className="my-3 text-[13px] whitespace-pre-wrap text-dim select-text">{update.notes}</p>
          <div className="flex flex-col gap-2">
            <Button primary onClick={() => installUpdate()} disabled={installing}>
              {installing ? "Downloading" : "Install and Restart"}
            </Button>
            <Button onClick={() => showPane("target")} disabled={installing}>Later</Button>
          </div>
        </>
      ) : (
        <>
          <p className="mb-3 text-[13px] text-dim">{text}</p>
          {update.state !== "unset" && (
            <Button
              className="w-full"
              onClick={() => checkUpdate()}
              disabled={update.state === "checking"}
            >
              Check for Updates
            </Button>
          )}
        </>
      )}
    </div>
  );
}
