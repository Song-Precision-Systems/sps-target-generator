/* The app's building blocks: shadcn-style wrappers over Radix, drawn like the site. */

import { Check, ChevronDown, Info as InfoIcon } from "lucide-react";
import { Checkbox as RCheckbox, Select as RSelect, Slider as RSlider, Switch as RSwitch, ToggleGroup, Tooltip } from "radix-ui";
import { memo, useId, useState } from "react";
import type { ComponentProps, KeyboardEvent, ReactNode } from "react";
import { cn } from "../lib/cn";

function Bubble({ children }: { children: ReactNode }) {
  return (
    <Tooltip.Portal>
      <Tooltip.Content
        side="top"
        sideOffset={6}
        collisionPadding={8}
        className="pointer-events-none z-50 max-w-60 rounded-[6px] border border-edge bg-raised px-3 py-2 text-xs/[18px] text-fg"
      >
        {children}
      </Tooltip.Content>
    </Tooltip.Portal>
  );
}

/** The small (i) that says what something does. Not a tab stop, so Tab still
    goes from one value to the next. */
export const Info = memo(function Info({ label, text, className }: { label: string; text: string; className?: string }) {
  const [open, setOpen] = useState(false);
  return (
    <Tooltip.Root open={open} onOpenChange={setOpen}>
      <Tooltip.Trigger asChild>
        <button
          type="button"
          tabIndex={-1}
          data-info
          aria-label={`About ${label}`}
          // Pressing it shows the text too, and leaves the cursor where it was.
          onPointerDown={(e) => e.preventDefault()}
          onMouseDown={(e) => e.preventDefault()}
          onClick={(e) => (e.preventDefault(), setOpen(true))}
          className={cn(
            "relative grid size-3.5 shrink-0 place-items-center text-mute/75 transition-colors duration-150 before:absolute before:-inset-[5px] hover:text-fg",
            className,
          )}
        >
          <InfoIcon size={14} strokeWidth={1.75} />
        </button>
      </Tooltip.Trigger>
      <Bubble>{text}</Bubble>
    </Tooltip.Root>
  );
});

/** The same explanation on a control that has no room for an icon. */
export function Tip({ text, children }: { text: string; children: ReactNode }) {
  return (
    <Tooltip.Root delayDuration={500}>
      <Tooltip.Trigger asChild>
        <span className="inline-flex">{children}</span>
      </Tooltip.Trigger>
      <Bubble>{text}</Bubble>
    </Tooltip.Root>
  );
}

/** A heading with a hairline running to the right. */
export function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="px-4 pt-4 pb-2">
      <h2 className="mb-2.5 flex items-center gap-2 text-[13px] font-normal">
        <span className="text-fg">{title}</span>
        <span className="ml-1 h-px flex-1 bg-line" />
      </h2>
      {children}
    </section>
  );
}

export function Button({
  primary,
  className,
  children,
  ...rest
}: ComponentProps<"button"> & { primary?: boolean }) {
  return (
    <button
      type="button"
      className={cn(
        "cut h-9 px-4 font-display text-xs font-semibold tracking-[0.1em] uppercase transition-colors duration-150 disabled:opacity-60",
        primary ? "bg-bone text-ink hover:bg-bone-hover" : "cut-line text-fg",
        className,
      )}
      {...rest}
    >
      <span>{children}</span>
    </button>
  );
}

/** A small plain button for secondary actions. */
export function Chip({ className, ...rest }: ComponentProps<"button">) {
  return (
    <button
      type="button"
      className={cn(
        "h-6.5 shrink-0 rounded-[4px] border border-line px-2 text-xs text-fg transition-colors duration-150 hover:border-edge hover:bg-raised disabled:pointer-events-none disabled:opacity-40",
        className,
      )}
      {...rest}
    />
  );
}

/** The configurator's toggle group, with a fill that slides to the choice. */
export function Segmented({
  label,
  value,
  options,
  onChange,
}: {
  label: string;
  value: string;
  options: [string, string][];
  onChange: (v: string) => void;
}) {
  const at = Math.max(0, options.findIndex(([k]) => k === value));
  return (
    <ToggleGroup.Root
      type="single"
      aria-label={label}
      value={value}
      onValueChange={(v) => v && onChange(v)}
      className="relative flex h-8 overflow-hidden rounded-[6px] border border-line"
    >
      <span
        aria-hidden
        className="absolute inset-y-0 left-0 bg-bone transition-transform duration-180 ease-site"
        style={{ width: `${100 / options.length}%`, transform: `translateX(${at * 100}%)` }}
      />
      {options.map(([key, text]) => (
        <ToggleGroup.Item
          key={key}
          value={key}
          className="relative flex-1 text-[13px] text-dim transition-colors duration-150 hover:text-fg focus-visible:-outline-offset-2 data-[state=on]:font-medium data-[state=on]:text-ink data-[state=on]:outline-ink"
        >
          {text}
        </ToggleGroup.Item>
      ))}
    </ToggleGroup.Root>
  );
}

export function Select({
  id,
  label,
  value,
  options,
  onChange,
  boxed,
}: {
  id?: string;
  label: string;
  value: string;
  options: [string, string][];
  onChange: (v: string) => void;
  boxed?: boolean;
}) {
  return (
    <RSelect.Root value={value} onValueChange={onChange}>
      <RSelect.Trigger
        id={id}
        aria-label={label}
        className={cn(
          "flex items-center gap-2 text-[13px] whitespace-nowrap",
          boxed
            ? "h-7 rounded-[6px] border border-line bg-raised px-2.5 hover:border-edge"
            : "h-full justify-end font-mono text-fg",
        )}
      >
        <RSelect.Value />
        {boxed && (
          <RSelect.Icon>
            <ChevronDown size={14} strokeWidth={2} />
          </RSelect.Icon>
        )}
      </RSelect.Trigger>
      <RSelect.Portal>
        <RSelect.Content
          position="popper"
          align="end"
          sideOffset={4}
          className="z-50 max-h-(--radix-select-content-available-height) min-w-(--radix-select-trigger-width) overflow-hidden rounded-[6px] border border-edge bg-raised p-1"
        >
          <RSelect.Viewport>
            {options.map(([key, text]) => (
              <RSelect.Item
                key={key}
                value={key}
                className="rounded-[4px] px-2.5 py-1.5 text-[13px] outline-none data-highlighted:bg-line data-[state=checked]:bg-bone data-[state=checked]:text-ink"
              >
                <RSelect.ItemText>{text}</RSelect.ItemText>
              </RSelect.Item>
            ))}
          </RSelect.Viewport>
        </RSelect.Content>
      </RSelect.Portal>
    </RSelect.Root>
  );
}

/** How finely a long track is divided. */
const TRACK = 2000;

/** A track filled from its start, or from the middle when it goes both ways.
    One with many steps gives the small ones more of the track, so that a size
    is as easy to set on a large sheet as on a small one. */
export function Slider({
  label,
  text,
  min,
  max,
  at,
  onSlide,
  onDone,
}: {
  label: string;
  /** The value as people read it. */
  text: string;
  min: number;
  max: number;
  at: number;
  onSlide: (to: number) => void;
  onDone: () => void;
}) {
  const long = min >= 0 && max - min > 100;
  const part = (v: number) => {
    const p = (v - min) / (max - min);
    return (long ? Math.sqrt(p) : p) * 100;
  };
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
  const from = part(Math.min(Math.max(0, min), max));
  const [a, b] = [Math.min(from, part(at)), Math.max(from, part(at))];
  return (
    <RSlider.Root
      min={long ? 0 : min}
      max={long ? TRACK : max}
      step={1}
      value={[long ? (part(at) / 100) * TRACK : at]}
      onKeyDown={press}
      onValueChange={([to]) => {
        if (to !== undefined) onSlide(long ? Math.round(min + (max - min) * (to / TRACK) ** 2) : to);
      }}
      onValueCommit={onDone}
      className="relative flex h-5 w-full touch-none items-center"
    >
      {/* Inset by half the thumb, which is how far its middle can go. */}
      <RSlider.Track className="relative mx-1.5 h-0.5 flex-1 rounded-full bg-edge">
        <span className="absolute inset-y-0 rounded-full bg-bone" style={{ left: `${a}%`, width: `${b - a}%` }} />
        {min < 0 && max > 0 && (
          <span className="absolute -top-0.5 h-1.5 w-px -translate-x-1/2 bg-mute" style={{ left: `${from}%` }} />
        )}
      </RSlider.Track>
      <RSlider.Thumb
        aria-label={`${label} Slider`}
        aria-valuetext={text}
        className="block size-3 rounded-full bg-bone transition-colors duration-150 hover:bg-fg"
      />
    </RSlider.Root>
  );
}

export function Checkbox({
  label,
  checked,
  onChange,
}: {
  label: string;
  checked: boolean;
  onChange: (on: boolean) => void;
}) {
  const id = useId();
  return (
    <span className="flex min-w-0 items-center gap-2">
      <RCheckbox.Root
        id={id}
        checked={checked}
        onCheckedChange={(v) => onChange(v === true)}
        className="grid size-4 shrink-0 place-items-center rounded-[3px] border border-edge transition-colors duration-150 hover:border-mute data-[state=checked]:border-bone data-[state=checked]:bg-bone"
      >
        <RCheckbox.Indicator>
          <Check size={12} strokeWidth={2.5} className="text-ink" />
        </RCheckbox.Indicator>
      </RCheckbox.Root>
      <label htmlFor={id} className="truncate text-[13px] text-fg">
        {label}
      </label>
    </span>
  );
}

export function Switch({
  id,
  label,
  on,
  onChange,
}: {
  id?: string;
  label: string;
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <span className="flex items-center gap-2.5">
      <span className="font-mono text-[13px] text-fg">{on ? "On" : "Off"}</span>
      <RSwitch.Root
        id={id}
        aria-label={label}
        checked={on}
        onCheckedChange={onChange}
        className="h-4 w-7 rounded-full border border-edge transition-colors duration-150 data-[state=checked]:border-bone data-[state=checked]:bg-bone"
      >
        <RSwitch.Thumb className="block size-2.5 translate-x-0.5 rounded-full bg-dim transition-transform duration-150 ease-site data-[state=checked]:translate-x-3.5 data-[state=checked]:bg-ink" />
      </RSwitch.Root>
    </span>
  );
}
