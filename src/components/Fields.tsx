import { cn } from "cn";
import { memo, useEffect, useId, useRef, useState } from "react";
import type { ReactNode } from "react";
import { Field as Line, FieldError, FieldLabel, FieldTitle } from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { InputGroup, InputGroupAddon, InputGroupInput } from "@/components/ui/input-group";
import { Switch } from "@/components/ui/switch";
import type { Field, Slide } from "../lib/api";
import { complain, useActions, useApp, useSpot } from "../lib/store";
import { Choice, Info, Segmented, ValueSlider } from "./Controls";

const SPOT = "relative -mx-2 -my-1 rounded-md px-2 py-1";

const errorId = (htmlId?: string) => htmlId && `${htmlId}-error`;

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
  id?: string;
  label: string;
  help: string;
  children: ReactNode;
  below?: ReactNode;
  error?: string;
  htmlFor?: string;
  narrow?: boolean;
}) {
  const spot = useSpot<HTMLDivElement>(id);
  const bubble = useRef<HTMLDivElement>(null);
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

export function Readout({ label, help, value, same }: {
  label: string;
  help: string;
  value: string;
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

const PAUSE = 60;
const NOTCH = 50;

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
  onError?: (e: string) => void;
  grouped?: boolean;
}) {
  const { view, run } = useApp();
  const [draft, setDraft] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);
  const visit = useRef(0);
  const timer = useRef(0);
  const refused = useRef(false);
  const text = draft ?? value;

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

const TOGETHER = 600;

const Slide = memo(function Slide({ field, slide }: { field: Field; slide: Slide }) {
  const { run } = useActions();
  const [held, setHeld] = useState<Slide | null>(null);
  const visit = useRef(0);
  const last = useRef(-Infinity);
  const next = useRef<number | null>(null);
  const busy = useRef(false);
  const done = useRef(true);
  const { min, max, at, sheets } = held ?? slide;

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
  const slider = (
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
        setHeld({ min, max, at: to, sheets });
        void send();
      }}
      onDone={() => {
        done.current = true;
        settle();
      }}
    />
  );
  if (!sheets) return slider;
  const stops = Array.from({ length: max - min + 1 }, (_, i) => min + i);
  return (
    <>
      {slider}
      <div aria-hidden className="mt-1.5 flex h-4 justify-between px-1.5 text-[0.625rem]/4 tabular-nums">
        {stops.map((n) => (
          <span
            key={n}
            className={cn(
              "flex w-0 justify-center",
              Math.abs(at - n) < 1e-6 ? "font-medium text-foreground" : "text-muted-foreground",
            )}
          >
            {n}
          </span>
        ))}
      </div>
    </>
  );
});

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
