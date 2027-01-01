import type { Mark } from './bindings/Mark.ts';

/** How far from the character the arrow is, as a share of the height. */
const REACH = 0.13;

/** Where the arrow next to the character goes and which way it points, in
 *  pixels and degrees. There is none when the way is as near as the arrow. The
 *  game keeps the character in the middle of its map. */
export function arrow(to: Mark, width: number, height: number): { x: number; y: number; turn: number } | null {
  const dx = (to.x - 0.5) * width;
  const dy = (to.y - 0.5) * height;
  const far = Math.hypot(dx, dy);
  const reach = REACH * height;
  if (far < reach * 1.5) return null;
  return {
    x: width / 2 + (dx / far) * reach,
    y: height / 2 + (dy / far) * reach,
    turn: (Math.atan2(dy, dx) * 180) / Math.PI
  };
}
