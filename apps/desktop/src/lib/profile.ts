import type { Profile } from './bindings/Profile.ts';
import type { Targets } from './bindings/Targets.ts';
import type { Step } from './bindings/Step.ts';
import type { Calculated } from './bindings/Calculated.ts';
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

/** The calculated resistance for a box of the form. */
export function calculatedFor(key: keyof Targets, c: Calculated | null): number | null {
  const r = c?.resistances;
  if (!r) return null;
  return { fireResistance: r.fire, coldResistance: r.cold, lightningResistance: r.lightning, chaosResistance: r.chaos }[key];
}

/** The character as the app judges it: a typed number wins over a calculated one. */
export function withCalculated(p: Profile, c: Calculated | null): Profile {
  const filled = resistances.map(([key]) => [key, p.stats[key] ?? calculatedFor(key, c)]);
  return { ...p, stats: { ...p.stats, ...Object.fromEntries(filled) } };
}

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

/** Asks for the resistances that have a target but no number. */
export function unknownResistances(p: Profile): string | null {
  const unknown = resistances.filter(([key]) => p.targets[key] !== null && p.stats[key] === null);
  return unknown.length ? `현재 ${unknown.map(([, l]) => l).join(', ')} 저항을 입력하세요.` : null;
}

/** What to do next without a roadmap, three at most: first what the
 *  comparison still needs, then the largest gap to a target. One place is kept
 *  for the campaign. */
export function nextSteps(p: Profile, emptySlots: string[], hasBuild = false, campaign: Step[] = []): { text: string; href: string }[] {
  const steps: { text: string; href: string }[] = [];
  if (hasBuild && p.stats.level === null) {
    steps.push({ text: '캐릭터 레벨을 입력하세요. 빌드 파일에서 레벨에 맞는 추천 옵션을 찾아 드립니다.', href: '/character' });
  } else if (!hasBuild && !p.buildType) {
    steps.push({ text: '사용 중인 빌드 파일을 불러오거나 빌드 유형을 선택하세요. 이 빌드를 기준으로 아이템을 평가합니다.', href: '/character/build' });
  }
  const unknown = unknownResistances(p);
  if (unknown) steps.push({ text: unknown, href: '/character' });
  if (emptySlots.length) {
    steps.push({ text: `착용 중인 장비를 등록하세요. 아직 등록하지 않은 부위가 ${emptySlots.length}개 있습니다.`, href: '/character/gear' });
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
  const [quest] = campaign;
  if (!quest) return steps.slice(0, 3);
  return [...steps.slice(0, 2), { text: quest.details[0] ? `${quest.text} (${quest.details[0]})` : quest.text, href: '/guide' }];
}
