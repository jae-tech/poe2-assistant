import { expect, test } from 'vitest';
import type { Properties } from './bindings/Properties';
import { printed, required } from './properties.ts';

const none: Properties = {
  quality: null, physical: null, elemental: [], chaos: null, criticalChance: null, attacksPerSecond: null,
  reloadTime: null, armour: null, evasion: null, energyShield: null, blockChance: null, spirit: null, sockets: 0, socketed: [], flask: null
};

test('only the numbers the item has are shown', () => {
  expect(printed({ properties: none })).toEqual([]);
  const crossbow = { ...none, physical: { min: 23, max: 80 }, elemental: [{ min: 1, max: 9 }], criticalChance: 5, attacksPerSecond: 1.65 };
  expect(printed({ properties: crossbow })).toEqual([
    ['물리 피해', '23~80'],
    ['원소 피해', '1~9'],
    ['치명타 명중 확률', '5.00%'],
    ['초당 공격 횟수', '1.65']
  ]);
});

test('a charm has a duration and charges but recovers nothing', () => {
  const flask = { amount: null, seconds: 3.7, used: 14, capacity: 40, effect: [] };
  expect(printed({ properties: { ...none, flask } })).toEqual([
    ['지속시간', '3.7초'],
    ['충전', '40 중 14 소모']
  ]);
});

test('the runes in the sockets are named', () => {
  expect(printed({ properties: { ...none, sockets: 2, socketed: ['철 룬', '상위 철 룬'] } })).toEqual([
    ['홈', '2개'],
    ['장착한 룬', '철 룬, 상위 철 룬']
  ]);
});

test('requirements are one line', () => {
  const need = (value: number) => ({ value, unmet: false });
  expect(required({ requirements: { level: need(26), strength: need(28), dexterity: null, intelligence: null } })).toBe('레벨 26, 힘 28');
  expect(required({ requirements: { level: null, strength: null, dexterity: null, intelligence: null } })).toBe('');
});
