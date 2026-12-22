import type { Profile } from './bindings/Profile.ts';
import type { Targets } from './bindings/Targets.ts';
import { entered } from './format.ts';

export const blankProfile = (): Profile => ({
  id: 0,
  name: '',
  className: '',
  ascendancy: '',
  league: '',
  patch: '',
  mainSkill: '',
  buildType: null,
  stats: {
    level: null, strength: null, dexterity: null, intelligence: null, spirit: null, spiritReserved: null,
    fireResistance: null, coldResistance: null, lightningResistance: null, chaosResistance: null
  },
  targets: { fireResistance: 75, coldResistance: 75, lightningResistance: 75, chaosResistance: null }
});

export const resistances: [keyof Targets, string][] = [
  ['fireResistance', '화염'],
  ['coldResistance', '냉기'],
  ['lightningResistance', '번개'],
  ['chaosResistance', '카오스']
];

const numbers = <T extends object>(o: T) =>
  Object.fromEntries(Object.entries(o).map(([k, v]) => [k, entered(v)])) as T;

/** Number boxes hold `undefined` when emptied; the app stores `null`. */
export function cleaned(p: Profile): Profile {
  return { ...p, stats: numbers(p.stats), targets: numbers(p.targets) };
}

export function sameProfile(a: Profile, b: Profile): boolean {
  const flat = ({ stats, targets, ...rest }: Profile): Record<string, unknown> => ({ ...rest, ...prefixed('s', stats), ...prefixed('t', targets) });
  const x = flat(cleaned(a));
  const y = flat(cleaned(b));
  return Object.keys({ ...x, ...y }).every((k) => (x[k] ?? null) === (y[k] ?? null));
}

const prefixed = (mark: string, o: object) =>
  Object.fromEntries(Object.entries(o).map(([k, v]) => [`${mark}.${k}`, v]));

/** What to do next, three at most: first what the comparison still needs,
 *  then the largest gap to a target. */
export function nextSteps(p: Profile, emptySlots: string[], hasBuild = false): { text: string; href: string }[] {
  const steps: { text: string; href: string }[] = [];
  if (hasBuild && p.stats.level === null) {
    steps.push({ text: '캐릭터 레벨을 입력하세요. 빌드 파일에서 지금 레벨의 기준을 찾습니다.', href: '/character' });
  } else if (!hasBuild && !p.buildType) {
    steps.push({ text: '따라 하는 빌드 파일을 불러오거나 빌드 유형을 고르세요. 어떤 옵션이 좋은지 판단하는 기준이 됩니다.', href: '/character/build' });
  }
  const unknown = resistances.filter(([key]) => p.targets[key] !== null && p.stats[key] === null);
  if (unknown.length) {
    steps.push({ text: `현재 ${unknown.map(([, l]) => l).join(', ')} 저항을 입력하세요.`, href: '/character' });
  }
  if (emptySlots.length) {
    steps.push({ text: `끼고 있는 장비를 등록하세요. 아직 등록하지 않은 자리가 ${emptySlots.length}곳입니다.`, href: '/character/gear' });
  }
  const [widest] = resistances
    .map(([key, label]) => ({ label, gap: (p.targets[key] ?? 0) - (p.stats[key] ?? Infinity) }))
    .filter((g) => g.gap > 0)
    .sort((a, b) => b.gap - a.gap);
  if (widest) {
    const { label, gap } = widest;
    steps.push({
      text: `${label} 저항이 목표보다 ${gap}% 부족합니다. ${label} 저항이 붙은 장비를 찾아보세요.`,
      href: '/character'
    });
  }
  return steps.slice(0, 3);
}
