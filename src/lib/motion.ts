import { animate, stagger } from "animejs";

/** Follows the Windows "Animation effects" switch. */
export const still = () => matchMedia("(prefers-reduced-motion: reduce)").matches;

/** Panels rise and fade in once, on launch. */
export function riseIn(targets: Element[]) {
  if (still()) return;
  animate(targets, {
    opacity: [0, 1],
    translateY: [8, 0],
    duration: 200,
    delay: stagger(40),
    ease: "outQuad",
  });
}

export function fadeIn(target: Element) {
  if (still()) return;
  animate(target, { opacity: [0, 1], duration: 120, ease: "outQuad" });
}

export function settle(target: Element) {
  if (still()) return;
  animate(target, { scale: [0.98, 1], duration: 160, ease: "outQuad" });
}
