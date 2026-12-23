import type { OverlayLayout } from './bindings/OverlayLayout';

/** The same limits are in `overlay.rs`. */
const WIDTH = { min: 340, max: 640 };
const HEIGHT = { min: 200, max: 1000 };
/** Pulling only the width moves the pointer a little up or down too. */
const STEADY = 8;

const within = (n: number, { min, max }: { min: number; max: number }) => Math.round(Math.min(max, Math.max(min, n)));

/** The layout after pulling the corner by `dx` and `dy`. The window is never
 *  taller than its content, so pulling it past the end only raises the limit. */
export function resized(
  from: OverlayLayout,
  shown: number,
  needed: number,
  dx: number,
  dy: number
): OverlayLayout {
  const width = within(from.width + dx, WIDTH);
  if (Math.abs(dy) < STEADY) return { ...from, width };
  const height = within(shown + dy, HEIGHT);
  return { ...from, width, maxHeight: height < needed ? height : Math.max(from.maxHeight, height) };
}
