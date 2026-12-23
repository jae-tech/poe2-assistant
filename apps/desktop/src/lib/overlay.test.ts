import { expect, test } from 'vitest';
import { resized } from './overlay.ts';

const from = { width: 380, maxHeight: 680, pinned: false };

test('pulling sideways changes only the width', () => {
  expect(resized(from, 300, 300, 60, 4)).toEqual({ ...from, width: 440 });
});

test('pulling up cuts the window below its content', () => {
  expect(resized(from, 500, 500, 0, -100).maxHeight).toBe(400);
});

test('a short item does not lower the limit for a long one', () => {
  expect(resized(from, 300, 300, 0, 40).maxHeight).toBe(680);
});

test('a cut window can be pulled open again', () => {
  expect(resized({ ...from, maxHeight: 400 }, 400, 900, 0, 200).maxHeight).toBe(600);
});

test('the size stays usable', () => {
  expect(resized(from, 500, 500, -900, -900)).toEqual({ ...from, width: 340, maxHeight: 200 });
  expect(resized(from, 680, 5000, 900, 5000)).toEqual({ ...from, width: 640, maxHeight: 1000 });
});
