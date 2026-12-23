import { expect, test } from 'vitest';
import type { SlotComparison } from './bindings/SlotComparison';
import { equipChoices, shownSlots } from './labels.ts';

const worn = (slot: string, name: string, outlook = 'better') =>
  ({ slot, replaces: [name], outlook }) as unknown as SlotComparison;

test('a jewel goes into the first free socket or takes the place of the best swap', () => {
  expect(equipChoices('jewel')).toEqual([['jewel1', '착용 중인 주얼로 등록']]);
  expect(equipChoices('jewel', [worn('jewel2', '나'), worn('jewel1', '가')])).toEqual([
    ['jewel3', '착용 중인 주얼로 등록'],
    ['jewel2', '나 대신 등록']
  ]);
  expect(equipChoices('jewel', [worn('jewel1', '가', 'same')])).toEqual([]);
});

test('only one free jewel socket is listed', () => {
  const slots = [
    { slot: 'belt', item: null },
    { slot: 'jewel1', item: {} },
    { slot: 'jewel2', item: null },
    { slot: 'jewel3', item: null }
  ] as const;
  expect(shownSlots([...slots]).map((s) => s.slot)).toEqual(['belt', 'jewel1', 'jewel2']);
});
