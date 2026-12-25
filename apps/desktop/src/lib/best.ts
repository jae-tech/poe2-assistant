import type { EquipSlot } from './bindings/EquipSlot';
import type { RankedMod } from './bindings/RankedMod';
import { signed } from './format';

/** The slots with modifiers to compare: no flasks, charms or jewels. */
const slots: EquipSlot[] = [
  'mainHand',
  'offHand',
  'helmet',
  'body',
  'gloves',
  'boots',
  'amulet',
  'ringLeft',
  'ringRight',
  'belt'
];

export function comparable<T extends { slot: EquipSlot; covered: boolean }>(all: T[]): T[] {
  return all.filter((s) => slots.includes(s.slot) && !s.covered);
}

/** `(17-19)%` reads better as `17~19%` once nothing has to be parsed. */
export function readable(line: string): string {
  return line.replace(/\(([\d.]+)-([\d.]+)\)~\(([\d.]+)-([\d.]+)\)/g, '$1~$2에서 $3~$4').replace(/\(([\d.]+)-([\d.]+)\)/g, '$1~$2');
}

/** What speaks for the modifier. A change that rounds to nothing is left out. */
export function reasons(m: RankedMod): string[] {
  const out: string[] = [];
  const damage = signed((m.damage ?? 0) * 100);
  if (damage !== '0') out.push(`스킬 피해 ${damage}%`);
  if (m.place !== null) out.push(`빌드 메모 ${m.place}순위`);
  if (m.enough) out.push('저항은 이미 충분함');
  return out;
}
