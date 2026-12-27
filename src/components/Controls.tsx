/* Small arrangements of shadcn/ui components, used by the bars and panels.
   Everything drawn is one of the files in ./ui. */

import { InfoIcon, type LucideIcon } from "lucide-react";
import { memo, useEffect, useId, useRef, useState } from "react";
import type { ComponentProps, CSSProperties, KeyboardEvent, ReactNode } from "react";
import { Button } from "@/components/ui/button";
import { Checkbox } from "@/components/ui/checkbox";
import { Field, FieldGroup, FieldLabel } from "@/components/ui/field";
import { Kbd } from "@/components/ui/kbd";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@/components/ui/select";
import { Slider } from "@/components/ui/slider";
import { Toggle } from "@/components/ui/toggle";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { Tooltip, TooltipContent, TooltipTrigger } from "@/components/ui/tooltip";

/** The small (i) that says what something does. Not a tab stop, so Tab still
    goes from one value to the next. */
export const Info = memo(function Info({ label, text }: { label: string; text: string }) {
  const [open, setOpen] = useState(false);
  return (
    <Tooltip open={open} onOpenChange={setOpen} delayDuration={150}>
      <TooltipTrigger asChild>
        <Button
          variant="ghost"
          size="icon-xs"
          tabIndex={-1}
          aria-label={`About ${label}`}
          // Pressing it shows the text too, and leaves the cursor where it was.
          onPointerDown={(e) => e.preventDefault()}
          onMouseDown={(e) => e.preventDefault()}
          onClick={(e) => (e.preventDefault(), setOpen(true))}
          className="text-muted-foreground"
        >
          <InfoIcon className="size-3" />
        </Button>
      </TooltipTrigger>
      <TooltipContent className="max-w-60">{text}</TooltipContent>
    </Tooltip>
  );
});

type TipSide = ComponentProps<typeof TooltipContent>["side"];

/** A name, and perhaps its keys, under the pointer. */
export function Tip({ text, keys, side = "bottom", children }: {
  text: string;
  keys?: string;
  side?: TipSide;
  children: ReactNode;
}) {
  return (
    <Tooltip>
      <TooltipTrigger asChild>{children}</TooltipTrigger>
      <TooltipContent side={side} className="max-w-60">
        {text}
        {keys && <Kbd>{keys}</Kbd>}
      </TooltipContent>
    </Tooltip>
  );
}

/** An icon with its name in a tooltip: a Toggle if it can be on, otherwise a Button. */
export function IconButton({ icon: Icon, name, keys, side, pressed, ...rest }: {
  icon: LucideIcon;
  name: string;
  keys?: string;
  side?: TipSide;
  pressed?: boolean;
} & Omit<ComponentProps<"button">, "name" | "className">) {
  return (
    <Tip text={name} keys={keys} side={side}>
      {/* Keeps the tooltip's own state off the toggle, and works while the button is off. */}
      <span className="inline-flex">
        {pressed === undefined ? (
          <Button variant="ghost" size="icon" aria-label={name} {...rest}>
            <Icon />
          </Button>
        ) : (
          <Toggle pressed={pressed} aria-label={name} className="w-7 px-0 [&_svg]:size-3.5!" {...rest}>
            <Icon />
          </Toggle>
        )}
      </span>
    </Tip>
  );
}

/** Settings that belong together, with a hairline between one group and the next. */
export function Section({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="p-4">
      <FieldGroup className="gap-3">
        {title && <h3 className="flex h-5 items-center text-xs/relaxed font-medium">{title}</h3>}
        {children}
      </FieldGroup>
    </section>
  );
}

/** A few choices, all on show. */
export function Segmented({ label, value, options, onChange }: {
  label: string;
  value: string;
  options: [string, string][];
  onChange: (v: string) => void;
}) {
  return (
    <ToggleGroup
      type="single"
      variant="outline"
      spacing={0}
      aria-label={label}
      value={value}
      onValueChange={(v) => v && onChange(v)}
      className="grid w-full auto-cols-fr grid-flow-col"
    >
      {options.map(([key, text]) => (
        <ToggleGroupItem key={key} value={key}>
          {text}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}

/** One of a list. */
export function Choice({ id, label, value, options, onChange }: {
  id?: string;
  label: string;
  value: string;
  options: [string, string][];
  onChange: (v: string) => void;
}) {
  return (
    <Select value={value} onValueChange={onChange}>
      <SelectTrigger id={id} aria-label={label} className="w-full">
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        {options.map(([key, text]) => (
          <SelectItem key={key} value={key}>
            {text}
          </SelectItem>
        ))}
      </SelectContent>
    </Select>
  );
}

/** How finely a long track is divided. */
const TRACK = 2000;

/** One with many steps gives the small ones more of the track, so that a size
    is as easy to set on a large sheet as on a small one. */
export function ValueSlider({ label, text, min, max, at, onSlide, onDone }: {
  label: string;
  /** The value as people read it. */
  text: string;
  min: number;
  max: number;
  at: number;
  onSlide: (to: number) => void;
  onDone: () => void;
}) {
  const root = useRef<HTMLSpanElement>(null);
  const long = min >= 0 && max - min > 100;
  // One that goes both ways fills from zero, not from the end.
  const both = min < 0 && max > 0;
  const part = (v: number) => `${((v - min) / (max - min)) * 100}%`;
  const fill = { "--from": part(Math.min(at, 0)), "--to": part(min + max - Math.max(at, 0)) };
  // The part that takes the focus is what has to say all this.
  useEffect(() => {
    const thumb = root.current?.querySelector("[role=slider]");
    thumb?.setAttribute("aria-label", `${label} Slider`);
    thumb?.setAttribute("aria-valuetext", text);
  }, [label, text]);
  // One press is one step, wherever on the track.
  const press = (e: KeyboardEvent) => {
    const by: Record<string, number> = {
      ArrowRight: 1,
      ArrowUp: 1,
      ArrowLeft: -1,
      ArrowDown: -1,
      PageUp: 10,
      PageDown: -10,
      Home: -Infinity,
      End: Infinity,
    };
    const d = by[e.key];
    if (!long || d === undefined) return;
    e.preventDefault();
    onSlide(Math.min(Math.max(Math.round(at) + d * (e.shiftKey ? 10 : 1), min), max));
    onDone();
  };
  return (
    <Slider
      ref={root}
      min={long ? 0 : min}
      max={long ? TRACK : max}
      step={1}
      style={both ? (fill as CSSProperties) : undefined}
      className={
        both
          ? "[&_[data-slot=slider-range]]:left-(--from)! [&_[data-slot=slider-range]]:right-(--to)!"
          : undefined
      }
      value={[long ? Math.sqrt((at - min) / (max - min)) * TRACK : at]}
      onKeyDown={press}
      onValueChange={([to]) => {
        if (to !== undefined) onSlide(long ? Math.round(min + (max - min) * (to / TRACK) ** 2) : to);
      }}
      onValueCommit={onDone}
      // A drag that ends where it began commits nothing.
      onLostPointerCapture={onDone}
    />
  );
}

export function Check({ label, checked, onChange }: {
  label: string;
  checked: boolean;
  onChange: (on: boolean) => void;
}) {
  const id = useId();
  return (
    <Field orientation="horizontal" className="w-auto">
      <Checkbox id={id} checked={checked} onCheckedChange={(v) => onChange(v === true)} />
      <FieldLabel htmlFor={id} className="font-normal whitespace-nowrap">
        {label}
      </FieldLabel>
    </Field>
  );
}