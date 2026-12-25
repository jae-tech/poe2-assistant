import { expect, test } from 'vitest';
import type { RankedMod } from './bindings/RankedMod';
import { comparable, readable, reasons } from './best';

const mod: RankedMod = { lines: [], itemLevel: 1, damage: null, place: null, worn: false, enough: false };

test('ranges are written with a tilde', () => {
  expect(readable('공격 속도 (17-19)% 증가')).toBe('공격 속도 17~19% 증가');
  expect(readable('물리 피해 (5-8)~(9-14) 추가')).toBe('물리 피해 5~8에서 9~14 추가');
  expect(readable('모든 근접 스킬 레벨 +4')).toBe('모든 근접 스킬 레벨 +4');
});

test('only what is known speaks for a modifier', () => {
  expect(reasons(mod)).toEqual([]);
  expect(reasons({ ...mod, damage: 0.0002 })).toEqual([]);
  expect(reasons({ ...mod, damage: 0.052, place: 2 })).toEqual(['스킬 피해 +5.2%', '빌드 메모 2순위']);
});

test('covered slots and flasks are left out', () => {
  const at = (slot: 'mainHand' | 'offHand' | 'lifeFlask', covered = false) => ({ slot, covered });
  expect(comparable([at('mainHand'), at('offHand', true), at('lifeFlask')])).toEqual([at('mainHand')]);
});
