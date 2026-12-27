/* Settings from the core as inline rows. */

import { memo, useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import { toast } from "sonner";
import type { Field, Slide } from "../lib/api";
import { cn } from "../lib/cn";
import { useActions, useApp, useSpot } from "../lib/store";
import { Info, Segmented, Select, Slider, Switch } from "./ui";

/** Label on the left, value on the right. An error hangs
    under the row, so nothing moves while the user is clicking. */
export function Row({
  id,
  label,
  help,
  children,
  below,
  error,
  htmlFor,
}: {
  /** The setting it is for, so that it can be pointed out. */
  id?: string;
  label: string;
  help: string;
  children: ReactNode;
  /** A slider under both. */
  below?: ReactNode;
  error?: string;
  htmlFor?: string;
}) {
  const spot = useSpot<HTMLDivElement>(id);
  return (
    <div ref={spot} className="relative -mx-2 rounded-[4px] px-2">
      <div className="flex h-8 items-center justify-between gap-3">
        <span className="flex shrink-0 items-center gap-1.5">
          <label htmlFor={htmlFor} className="text-[13px] text-dim">
            {label}
          </label>
          <Info label={label} text={help} />
        </span>
        {children}
      </div>
      {below}
      {error && (
        <p
          role="alert"
          className="pointer-events-none absolute top-full right-2 z-10 rounded-[4px] border border-edge bg-raised px-2 py-1 text-xs text-fg"
        >
          {error}
        </p>
      )}
    </div>
  );
}

/** Label above, with something as wide as the panel below. */
export function Stack({ id, label, help, children }: {
  id?: string;
  label: string;
  help: string;
  children: ReactNode;
}) {
  const spot = useSpot<HTMLDivElement>(id);
  return (
    <div ref={spot} className="-mx-2 rounded-[4px] px-2 pb-2">
      <div className="flex h-8 items-center gap-1.5">
        <span className="text-[13px] text-dim">{label}</span>
        <Info label={label} text={help} />
      </div>
      {children}
    </div>
  );
}

/** Something worked out, not set. */
export function Readout({ label, help, value, same }: {
  label: string;
  help: string;
  value: string;
  /** The same in another unit, on a line of its own. */
  same?: string;
}) {
  return (
    <Row
      label={label}
      help={help}
      below={same && <p className="-mt-1.5 pb-1.5 text-right font-mono text-xs text-dim select-text">{same}</p>}
    >
      <span className="min-w-0 truncate font-mono text-[13px] text-fg select-text">{value}</span>
    </Row>
  );
}

let visits = 0;

/** Wait this long after a keystroke before redrawing. */
const PAUSE = 60;
/** Wheel travel for one nudge; a touchpad sends many small pieces. */
const NOTCH = 50;

/**
 * Type to change: the sheet follows along. Enter or leaving the field settles
 * it, Escape puts it back. Arrow keys and the wheel nudge, ten times as far
 * with Shift.
 */
export function TextValue({
  id,
  htmlId,
  label,
  value,
  nudge,
  list,
  placeholder,
  error,
  onError,
  hug,
  className,
}: {
  id: string;
  htmlId?: string;
  label: string;
  value: string;
  nudge?: boolean;
  list?: string;
  placeholder?: string;
  error?: string;
  /** Shows errors; without it they are toasts. */
  onError?: (e: string) => void;
  /** Exactly as wide as the text. */
  hug?: boolean;
  className?: string;
}) {
  const { view, run } = useApp();
  // What is being typed. Null = show the setting itself.
  const [draft, setDraft] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const visit = useRef(0);
  const timer = useRef(0);
  const refused = useRef(false);
  const text = draft ?? value;

  /** Send what was typed. A refused value puts the sheet back as it was. */
  const send = async (typed: string) => {
    clearTimeout(timer.current);
    const now = visit.current;
    const problem = await run("edit", { id, value: typed, visit: now });
    if (problem) {
      refused.current = true;
      await run("cancel_typing", { visit: now });
    }
    return problem;
  };

  const commit = async () => {
    if (draft === null) return true;
    const problem = await send(draft);
    visit.current = ++visits;
    if (!problem) setDraft((d) => (d === draft ? null : d));
    if (onError) onError(problem ?? "");
    else if (problem) {
      toast.error(problem);
      setDraft(null);
    }
    return !problem;
  };

  // A refused value stays on show until something else changes.
  useEffect(() => {
    if (refused.current) refused.current = false;
    else if (document.activeElement !== input.current) {
      setDraft(null);
      onError?.("");
    }
  }, [view, onError]);
  useEffect(() => () => clearTimeout(timer.current), []);

  const step = useRef((_: number) => {});
  step.current = async (steps: number) => {
    if (!(await commit())) return;
    const problem = await run("nudge", { id, steps });
    if (problem) (onError ?? toast.error)(problem);
  };

  // React's wheel listener is passive, so it can't stop the panel scrolling.
  useEffect(() => {
    const el = input.current;
    if (!el || !nudge) return;
    let travel = 0;
    const wheel = (e: WheelEvent) => {
      if (document.activeElement !== el || e.ctrlKey) return;
      e.preventDefault();
      const d = e.deltaY || e.deltaX;
      if (d * travel < 0) travel = 0;
      travel += d;
      if (Math.abs(travel) < NOTCH) return;
      step.current((travel < 0 ? 1 : -1) * (e.shiftKey ? 10 : 1));
      travel = 0;
    };
    el.addEventListener("wheel", wheel, { passive: false });
    return () => el.removeEventListener("wheel", wheel);
  }, [nudge]);

  return (
    <input
      ref={input}
      id={htmlId}
      aria-label={label}
      aria-invalid={!!error}
      data-setting={draft === null ? "settled" : "typing"}
      list={list}
      placeholder={placeholder}
      value={text}
      spellCheck={false}
      autoComplete="off"
      style={hug ? { width: `${Math.max(1, text.length)}ch` } : undefined}
      onChange={(e) => {
        const typed = e.target.value;
        setDraft(typed);
        onError?.("");
        clearTimeout(timer.current);
        timer.current = window.setTimeout(() => void send(typed), PAUSE);
      }}
      onFocus={(e) => {
        visit.current = ++visits;
        e.target.select();
      }}
      onBlur={() => void commit()}
      onKeyDown={(e) => {
        if (e.key === "Enter") void commit();
        else if (e.key === "Escape" && draft !== null) {
          e.stopPropagation();
          clearTimeout(timer.current);
          setDraft(null);
          onError?.("");
          void run("cancel_typing", { visit: visit.current });
        } else if (nudge && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
          e.preventDefault();
          step.current((e.key === "ArrowUp" ? 1 : -1) * (e.shiftKey ? 10 : 1));
        }
      }}
      className={cn(
        "-mr-1.5 h-7 min-w-0 flex-1 rounded-[4px] bg-transparent px-1.5 text-right font-mono text-[13px] text-ellipsis text-fg placeholder:text-mute hover:bg-raised focus:bg-raised focus-visible:outline-offset-0",
        hug && "mr-0 box-content h-6 flex-none px-0 hover:bg-transparent",
        className,
      )}
    />
  );
}

/** Changes closer together than this undo as one, as with held arrow keys. */
const TOGETHER = 600;

/** The sheet follows the slider. While one step is being drawn only the latest
    one waits, so it never falls behind. */
const Slide = memo(function Slide({ field, slide }: { field: Field; slide: Slide }) {
  const { run } = useActions();
  // The range stays put while it is being dragged.
  const [held, setHeld] = useState<Slide | null>(null);
  const visit = useRef(0);
  const last = useRef(-Infinity);
  const next = useRef<number | null>(null);
  const busy = useRef(false);
  const done = useRef(true);
  const { min, max, at } = held ?? slide;

  const settle = () => {
    if (done.current && !busy.current && next.current === null) setHeld(null);
  };
  const send = async () => {
    if (busy.current) return;
    busy.current = true;
    while (next.current !== null) {
      const to = next.current;
      next.current = null;
      const problem = await run("slide", { id: field.id, to, visit: visit.current });
      if (problem) toast.error(problem);
    }
    busy.current = false;
    settle();
  };
  return (
    <div className="-mt-1 pb-1.5">
      <Slider
        label={field.label}
        text={field.value}
        min={min}
        max={max}
        at={at}
        onSlide={(to) => {
          const now = performance.now();
          if (done.current && now - last.current > TOGETHER) visit.current = ++visits;
          last.current = now;
          done.current = false;
          next.current = to;
          setHeld({ min, max, at: to });
          void send();
        }}
        onDone={() => {
          done.current = true;
          settle();
        }}
      />
    </div>
  );
});

/** Any setting from the core, as one inline row. */
export const FieldRow = memo(function FieldRow({ field }: { field: Field }) {
  const { edit } = useActions();
  const [error, setError] = useState("");
  const id = useId();
  return (
    <Row
      id={field.id}
      label={field.label}
      help={field.help}
      error={error}
      htmlFor={id}
      below={field.slide && <Slide field={field} slide={field.slide} />}
    >
      {field.kind === "toggle" ? (
        <Switch
          id={id}
          label={field.label}
          on={field.value === "true"}
          onChange={(on) => void edit(field.id, String(on))}
        />
      ) : field.kind === "choice" ? (
        <Select
          id={id}
          label={field.label}
          value={field.value}
          options={field.options}
          onChange={(v) => void edit(field.id, v)}
        />
      ) : (
        <span className="flex min-w-0 flex-1 items-center justify-end gap-1">
          {field.kind === "color" && (
            <span
              aria-hidden
              className="size-3.5 shrink-0 rounded-[3px] border border-edge"
              style={{ background: field.value }}
            />
          )}
          <TextValue
            id={field.id}
            htmlId={id}
            label={field.label}
            value={field.value}
            nudge={field.nudge}
            error={error}
            onError={setError}
            placeholder={field.empty}
            className={field.kind === "color" ? "max-w-24" : ""}
          />
        </span>
      )}
    </Row>
  );
});

/** A setting with a few choices, all on show. */
export const Choices = memo(function Choices({ field, label }: { field: Field; label: string }) {
  const { edit } = useActions();
  return (
    <Segmented
      label={label}
      value={field.value}
      options={field.options}
      onChange={(v) => void edit(field.id, v)}
    />
  );
});
