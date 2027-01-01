import { expect, test } from 'vitest';
import { arrow } from './map.ts';

test('the arrow points from the character to the way', () => {
  const right = arrow({ x: 0.9, y: 0.5 }, 1600, 1000)!;
  expect([right.x, right.y, right.turn]).toEqual([930, 500, 0]);
  const up = arrow({ x: 0.5, y: 0.1 }, 1600, 1000)!;
  expect([up.x, up.y, up.turn]).toEqual([800, 370, -90]);
});

test('the slant follows pixels, not shares of a wide screen', () => {
  expect(arrow({ x: 0.5 + 400 / 1600, y: 0.9 }, 1600, 1000)!.turn).toBeCloseTo(45);
});

test('a way right next to the character needs no arrow', () => {
  expect(arrow({ x: 0.55, y: 0.55 }, 1600, 1000)).toBeNull();
});
