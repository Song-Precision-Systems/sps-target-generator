import { toast } from "sonner";
import mark from "../../assets/mark.svg";
import { host } from "../../lib/api";
import { useApp } from "../../lib/store";
import { Button } from "../ui";

export function AboutPane() {
  const { view } = useApp();
  return (
    <div className="py-4 pr-2 pl-4">
      <img src={mark} alt="" className="mb-4 -ml-1 size-16" />
      <p className="font-display text-sm font-bold tracking-[0.18em] uppercase">
        Song Precision Systems
      </p>
      <p className="mt-1 text-[13px]">Target Generator</p>
      <p className="mt-1 font-mono text-xs text-dim">v{view.version}</p>
      <Button
        className="mt-4 w-full"
        onClick={() => void host.openWebsite().catch((e) => toast.error(String(e)))}
      >
        Visit Website
      </Button>
    </div>
  );
}
