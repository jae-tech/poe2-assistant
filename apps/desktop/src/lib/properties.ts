import type { DamageRange } from './bindings/DamageRange';
import type { Item } from './bindings/Item';
import { num } from './format.ts';

const range = (d: DamageRange) => `${num(d.min)}~${num(d.max)}`;

/** The numbers printed on the item, in the game's order and words. */
export function printed({ properties: p }: Pick<Item, 'properties'>): [label: string, value: string][] {
  const two = (n: number) => n.toFixed(2);
  const lines: [string, string | null][] = [
    ['퀄리티', p.quality && `+${num(p.quality)}%`],
    ['물리 피해', p.physical && range(p.physical)],
    ['원소 피해', p.elemental.map(range).join(', ')],
    ['카오스 피해', p.chaos && range(p.chaos)],
    ['치명타 명중 확률', p.criticalChance && `${two(p.criticalChance)}%`],
    ['초당 공격 횟수', p.attacksPerSecond && two(p.attacksPerSecond)],
    ['재장전 시간', p.reloadTime && two(p.reloadTime)],
    ['막기 확률', p.blockChance && `${num(p.blockChance)}%`],
    ['방어도', p.armour && num(p.armour)],
    ['회피', p.evasion && num(p.evasion)],
    ['에너지 보호막', p.energyShield && num(p.energyShield)],
    ['정신력', p.spirit && num(p.spirit)],
    ['회복량', p.flask?.amount ? num(p.flask.amount) : null],
    ['지속시간', p.flask?.seconds ? `${num(p.flask.seconds)}초` : null],
    ['충전', p.flask?.used && p.flask.capacity ? `${num(p.flask.capacity)} 중 ${num(p.flask.used)} 소모` : null],
    ['홈', p.sockets ? `${p.sockets}개` : null],
    ['장착한 룬', p.socketed.join(', ')]
  ].map(([label, value]) => [label as string, value ? String(value) : null]);
  return lines.filter((l): l is [string, string] => l[1] !== null);
}

/** What a character needs to wear it. */
export function required({ requirements: r }: Pick<Item, 'requirements'>): string {
  return [
    r.level && `레벨 ${r.level.value}`,
    r.strength && `힘 ${r.strength.value}`,
    r.dexterity && `민첩 ${r.dexterity.value}`,
    r.intelligence && `지능 ${r.intelligence.value}`
  ]
    .filter(Boolean)
    .join(', ');
}
