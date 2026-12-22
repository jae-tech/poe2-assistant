import { expect, it } from 'vitest';
import { shortcutText } from './shortcut';

const press = (code: string, held: object = {}) =>
  shortcutText({ code, altKey: false, ctrlKey: false, shiftKey: false, ...held });

it('writes modifiers before the key', () => {
  expect(press('KeyA', { altKey: true, ctrlKey: true })).toBe('Ctrl+Alt+A');
  expect(press('Digit3', { shiftKey: true })).toBe('Shift+3');
  expect(press('F6')).toBe('F6');
});

it('waits while only a modifier is held', () => {
  expect(press('AltLeft', { altKey: true })).toBeNull();
});
