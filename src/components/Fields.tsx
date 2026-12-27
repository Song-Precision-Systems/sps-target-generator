/* Settings from the core as inline rows. */

import { memo, useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import { Field as Line, FieldError, FieldLabel, FieldTitle } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group";
import { Switch } from "@/components/ui/switch";
import type { Field, Slide } from "../lib/api";
import { complain, useActions, useApp, useSpot } from "../lib/store";
import { Choice, Info, Segmented, ValueSlider } from "./Controls";

/** Lights up when it is pointed out, a little wider than what is in it. */
const SPOT = "relative -mx-2 -my-1 rounded-md px-2 py-1";

/** Ties a text box to the error under it. */
const errorId = (htmlId?: string) => htmlId && `${htmlId}-error`;

/** Label on the left, control on the right. An error hangs under the row, so
    nothing moves while the user is clicking. */
export function Row({
  id,
  label,
  help,
  children,
  below,
  error,
  htmlFor,
  narrow,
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
  /** The control is only as wide as it has to be. */
  narrow?: boolean;
}) {
  const spot = useSpot<HTMLDivElement>(id);
  const bubble = useRef<HTMLDivElement>(null);
  // Under the last row in view it would be out of sight.
  useEffect(() => {
    if (error) bubble.current?.scrollIntoView({ block: "nearest" });
  }, [error]);
  return (
    <div ref={spot} className={SPOT}>
      <Line orientation="horizontal" className="h-7 justify-between">
        <span className="flex shrink-0 items-center gap-0.5">
          <FieldLabel htmlFor={htmlFor} className="font-normal">
            {label}
          </FieldLabel>
          <Info label={label} text={help} />
        </span>
        <div className={narrow ? "flex min-w-0 justify-end" : "flex w-35 shrink-0"}>{children}</div>
      </Line>
      {below && <div className="pt-2.5 pb-1.5">{below}</div>}
      {error && (
        <FieldError
          ref={bubble}
          id={errorId(htmlFor)}
          className="pointer-events-none absolute top-8 right-2 z-10 rounded-md bg-popover px-2 py-1 shadow-md ring-1 ring-foreground/10"
        >
          {error}
        </FieldError>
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
    <div ref={spot} className={SPOT}>
      <Line className="gap-1.5">
        <span className="flex items-center gap-0.5">
          <FieldTitle className="font-normal">{label}</FieldTitle>
          <Info label={label} text={help} />
        </span>
        {children}
      </Line>
    </div>
  );
}

/** Something worked out, not set. */
export function Readout({ label, help, value, same }: {
  label: string;
  help: string;
  value: string;
  /** The same in another unit, after it. */
  same?: string;
}) {
  return (
    <Row label={label} help={help} narrow>
      <span className="truncate tabular-nums select-text">
        {value}
        {same && <span className="text-muted-foreground"> = {same}</span>}
      </span>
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
  grouped,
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
  /** Next to something else in one box. */
  grouped?: boolean;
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
      complain(problem);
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
    if (problem) (onError ?? complain)(problem);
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

  const Box = grouped ? InputGroupInput : Input;
  return (
    <Box
      ref={input}
      id={htmlId}
      aria-label={label}
      aria-invalid={!!error}
      aria-describedby={error ? errorId(htmlId) : undefined}
      data-setting={draft === null ? "settled" : "typing"}
      list={list}
      placeholder={placeholder}
      value={text}
      spellCheck={false}
      autoComplete="off"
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
      className="tabular-nums"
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
      if (problem) complain(problem);
    }
    busy.current = false;
    settle();
  };
  return (
    <ValueSlider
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
  );
});

/** Any setting from the core, as one inline row. */
export const FieldRow = memo(function FieldRow({ field }: { field: Field }) {
  const { edit } = useActions();
  const [error, setError] = useState("");
  const id = useId();
  const text = (
    <TextValue
      id={field.id}
      htmlId={id}
      label={field.label}
      value={field.value}
      nudge={field.nudge}
      error={error}
      onError={setError}
      placeholder={field.empty}
      grouped={field.kind === "color"}
    />
  );
  return (
    <Row
      id={field.id}
      label={field.label}
      help={field.help}
      error={error}
      htmlFor={id}
      below={field.slide && <Slide field={field} slide={field.slide} />}
      narrow={field.kind === "toggle"}
    >
      {field.kind === "toggle" ? (
        <Switch
          id={id}
          aria-label={field.label}
          checked={field.value === "true"}
          onCheckedChange={(on) => void edit(field.id, String(on))}
        />
      ) : field.kind === "choice" ? (
        <Choice
          id={id}
          label={field.label}
          value={field.value}
          options={field.options}
          onChange={(v) => void edit(field.id, v)}
        />
      ) : field.kind === "color" ? (
        <InputGroup>
          <InputGroupAddon>
            <span aria-hidden className="size-3.5 rounded-sm border" style={{ background: field.value }} />
          </InputGroupAddon>
          {text}
        </InputGroup>
      ) : (
        text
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
