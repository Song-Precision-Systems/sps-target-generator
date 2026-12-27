import { toast } from "sonner";
import { Button } from "@/components/ui/button";
import { FieldDescription } from "@/components/ui/field";
import mark from "../../assets/mark.svg";
import { host } from "../../lib/api";
import { useApp } from "../../lib/store";
import { Section } from "../parts";

export function AboutPane() {
  const { view } = useApp();
  return (
    <Section>
      <img src={mark} alt="" className="-ml-1 size-14" />
      <div>
        <p className="font-display text-xs/5 font-bold tracking-[0.18em] uppercase">Song Precision Systems</p>
        <p>Target Generator</p>
        <FieldDescription className="tabular-nums">v{view.version}</FieldDescription>
      </div>
      <Button
        variant="outline"
        onClick={() => void host.openWebsite().catch((e) => toast.error(String(e)))}
      >
        Visit Website
      </Button>
    </Section>
  );
}
