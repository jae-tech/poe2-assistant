import { expect, it } from 'vitest';
import { blankProfile, nextSteps, sameProfile } from './profile';

const ready = () => {
  const p = blankProfile();
  p.id = 1;
  p.name = '나';
  p.buildType = 'spell';
  p.stats.level = 40;
  Object.assign(p.stats, { fireResistance: 75, coldResistance: 75, lightningResistance: 75 });
  return p;
};

it('does not count an emptied number box as a change', () => {
  const p = ready();
  const typed = structuredClone(p);
  (typed.stats as Record<string, unknown>).strength = undefined;
  expect(sameProfile(typed, p)).toBe(true);
  typed.stats.strength = 10;
  expect(sameProfile(typed, p)).toBe(false);
});

it('asks for missing information before giving goals', () => {
  const p = ready();
  p.buildType = null;
  p.stats.fireResistance = null;
  const steps = nextSteps(p, ['주무기', '투구']);
  expect(steps.map((s) => s.href)).toEqual(['/character/build', '/character', '/character/gear']);
  expect(steps[1]?.text).toContain('화염');
});

it('takes a build file instead of a build type, but needs the level', () => {
  const p = ready();
  p.buildType = null;
  expect(nextSteps(p, [], true)).toEqual([]);
  p.stats.level = null;
  expect(nextSteps(p, [], true)[0]?.text).toContain('레벨');
});

it('names the largest resistance gap', () => {
  const p = ready();
  p.stats.coldResistance = 60;
  p.stats.lightningResistance = 20;
  expect(nextSteps(p, [])[0]?.text).toBe('번개 저항이 목표보다 55% 부족합니다. 번개 저항이 붙은 장비를 찾아보세요.');
});

it('has nothing to say when all is entered and reached', () => {
  expect(nextSteps(ready(), [])).toEqual([]);
});
