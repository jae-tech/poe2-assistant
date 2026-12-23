import { describe, expect, it } from 'vitest';
import type { BuildGem } from './bindings/BuildGem';
import { gemsAt } from './gems';

const gem = (name: string, minLevel: number, maxLevel: number): BuildGem => ({ name, minLevel, maxLevel, note: '' });
const skills = [
  { gem: gem('몰려오는 강타', 1, 30), supports: [gem('포악함 I', 1, 15), gem('포악함 II', 16, 30)] },
  { gem: gem('산산조각', 31, 100), supports: [gem('여진 I', 31, 44), gem('여진 II', 45, 100), gem('포악함 II', 31, 100)] }
];

describe('gemsAt', () => {
  it('keeps what is in use at the level', () => {
    const { now } = gemsAt(skills, 44);
    expect(now.map((s) => s.gem.name)).toEqual(['산산조각']);
    expect(now[0]!.supports.map((g) => g.name)).toEqual(['여진 I', '포악함 II']);
  });
  it('lists the later changes in order', () => {
    expect(gemsAt(skills, 15).next).toEqual([
      { level: 16, changes: [{ skill: '몰려오는 강타', add: ['포악함 II'], drop: ['포악함 I'] }] },
      {
        level: 31,
        changes: [
          { skill: '몰려오는 강타', add: [], drop: ['스킬 젬'] },
          { skill: '산산조각', add: ['스킬 젬', '여진 I', '포악함 II'], drop: [] }
        ]
      },
      { level: 45, changes: [{ skill: '산산조각', add: ['여진 II'], drop: ['여진 I'] }] }
    ]);
    expect(gemsAt(skills, 45).next).toEqual([]);
  });
  it('shows everything without a level', () => {
    expect(gemsAt(skills, null)).toEqual({ now: skills, next: [] });
  });
});
