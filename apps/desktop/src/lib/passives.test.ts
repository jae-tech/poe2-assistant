import { describe, expect, it } from 'vitest';
import type { PassivesView } from './bindings/PassivesView';
import { counted, pointNotes } from './passives';

const view = (used: number, whole = true): PassivesView => ({
  level: 55,
  hasBuild: true,
  since: 2,
  whole,
  used,
  fromLevels: 54,
  fromQuests: 14,
  questsLeft: 2,
  taken: [],
  missing: [],
  next: [],
  extra: []
});

describe('pointNotes', () => {
  it('says how many points are left or unexplained', () => {
    expect(pointNotes(view(68))).toEqual([]);
    expect(pointNotes(view(66))[0]).toContain('2점');
    expect(pointNotes(view(70))[0]).toContain('2개 많습니다');
  });
  it('says nothing when the log has gaps', () => {
    expect(pointNotes(view(10, false))).toEqual([]);
  });
});

it('counts equal names once', () => {
  expect(counted([{ name: '힘' }, { name: '분노' }, { name: '힘' }])).toEqual([
    { name: '힘', count: 2 },
    { name: '분노', count: 1 }
  ]);
});
