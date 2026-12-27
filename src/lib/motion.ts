/** Follows the Windows "Animation effects" switch. */
export const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Quick at first, then slower: 1 - (1 - t)² as a curve. */
const easing = "cubic-bezier(0.3333, 0.6667, 0.6667, 1)";

/** Panels rise and fade in once, on launch. */
export function riseIn(targets: Element[]) {
  if (still()) return;
  targets.forEach((target, i) =>
    target.animate(
      { opacity: [0, 1], transform: ["translateY(8px)", "none"] },
      { duration: 200, delay: i * 40, easing, fill: "backwards" },
    ),
  );
}

export function fadeIn(target: Element) {
  if (!still()) target.animate({ opacity: [0, 1] }, { duration: 120, easing });
}

export function settle(target: Element) {
  if (!still()) target.animate({ scale: [0.98, 1] }, { duration: 160, easing });
}

/** Moves a number the same way, one step for each frame. Returns what stops it. */
export function glide(from: number, to: number, step: (v: number) => void) {
  const start = performance.now();
  const go = (now: number) => {
    const left = 1 - Math.min(Math.max((now - start) / 160, 0), 1);
    step(left ? from + (to - from) * (1 - left ** 2) : to);
    if (left) frame = requestAnimationFrame(go);
  };
  let frame = requestAnimationFrame(go);
  return () => cancelAnimationFrame(frame);
}
