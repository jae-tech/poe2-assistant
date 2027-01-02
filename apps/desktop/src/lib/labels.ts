import type { Action } from './bindings/Action';
import type { Demand } from './bindings/Demand';
import type { Shown } from './bindings/Shown';
import type { EquipSlot } from './bindings/EquipSlot';
import type { Item } from './bindings/Item';
import type { ItemClass } from './bindings/ItemClass';
import type { JewelUse } from './bindings/JewelUse';
import type { ModOrigin } from './bindings/ModOrigin';
import type { Potential } from './bindings/Potential';
import type { Outlook } from './bindings/Outlook';
import type { Rarity } from './bindings/Rarity';
import type { Risk } from './bindings/Risk';
import type { SlotComparison } from './bindings/SlotComparison';

export const rarityLabel: Record<Rarity, string> = {
  normal: '일반',
  magic: '마법',
  rare: '희귀',
  unique: '고유',
  other: '기타'
};

export const originLabel: Record<ModOrigin, string> = {
  implicit: '고정',
  prefix: '접두',
  suffix: '접미',
  unique: '고유',
  rune: '룬',
  enchant: '부여',
  unspecified: '옵션'
};

export const outlookLabel: Record<Outlook, string> = {
  better: '지금 장비보다 좋음',
  mixed: '더 좋지만 목표에 미달',
  similar: '지금 장비와 비슷함',
  worse: '지금 장비보다 나쁨',
  same: '착용 중인 장비',
  unknown: '추가 정보 필요'
};

const jewelOutlook: Record<Outlook, string> = {
  ...outlookLabel,
  better: '등록한 주얼보다 좋음',
  similar: '등록한 주얼과 비슷함',
  worse: '등록한 주얼보다 나쁨',
  same: '등록한 주얼'
};

export function outlookText(outlook: Outlook, itemClass: ItemClass): string {
  return (itemClass === 'jewel' ? jewelOutlook : outlookLabel)[outlook];
}

export const jewelUseLabel: Record<JewelUse, string> = {
  helps: '도움 됨',
  little: '도움 적음',
  conditional: '조건이 맞지 않음',
  unknown: '인식 못 함'
};

export const jewelUseTone: Record<JewelUse, string> = {
  helps: 'text-positive',
  little: 'text-muted',
  conditional: 'text-muted',
  unknown: 'text-muted'
};

export const riskLabel: Record<Risk, string> = {
  low: '낮음',
  medium: '보통',
  high: '높음',
  extreme: '매우 높음'
};

export const riskTone: Record<Risk, string> = {
  low: 'text-positive',
  medium: 'text-text',
  high: 'text-accent',
  extreme: 'text-negative'
};

export const actionTone: Record<Action, string> = {
  wear: 'text-positive',
  sellReview: 'text-accent',
  keep: 'text-accent',
  craftReview: 'text-accent',
  discard: 'text-negative',
  undecided: 'text-text'
};

export const demandTone: Record<Demand, string> = {
  high: 'text-accent',
  some: 'text-text',
  none: 'text-muted',
  unknown: 'text-muted'
};

export const potentialTone: Record<Potential, string> = {
  high: 'text-accent',
  some: 'text-text',
  none: 'text-muted',
  unknown: 'text-muted'
};

export const itemLinks = [
  { href: '/items', label: '아이템 분석' },
  { href: '/items/stash', label: '창고 정리' }
];

export const shownTone: Record<Shown, string> = {
  emphasized: 'text-accent',
  plain: 'text-text',
  hidden: 'text-muted',
  unknown: 'text-muted'
};

const slots: Partial<Record<ItemClass, [EquipSlot, string][]>> = {
  ring: [
    ['ringLeft', '왼쪽 반지로 등록'],
    ['ringRight', '오른쪽 반지로 등록']
  ],
  amulet: [['amulet', '목걸이로 등록']],
  belt: [['belt', '허리띠로 등록']],
  helmet: [['helmet', '투구로 등록']],
  bodyArmour: [['body', '갑옷으로 등록']],
  gloves: [['gloves', '장갑으로 등록']],
  boots: [['boots', '장화로 등록']],
  shield: [['offHand', '보조 장비로 등록']],
  buckler: [['offHand', '보조 장비로 등록']],
  focus: [['offHand', '보조 장비로 등록']],
  quiver: [['offHand', '보조 장비로 등록']],
  lifeFlask: [['lifeFlask', '생명력 플라스크로 등록']],
  manaFlask: [['manaFlask', '마나 플라스크로 등록']],
  charm: [
    ['charm1', '호신부 1로 등록'],
    ['charm2', '호신부 2로 등록'],
    ['charm3', '호신부 3으로 등록']
  ],
  other: []
};

const jewels: EquipSlot[] = ['jewel1', 'jewel2', 'jewel3', 'jewel4', 'jewel5', 'jewel6', 'jewel7', 'jewel8'];

/** Any socket will do for a jewel, so only a free one and the best swap are offered. */
function jewelChoices(compared: SlotComparison[]): [EquipSlot, string][] {
  const worn = compared.filter((s) => s.replaces.length);
  if (worn.some((s) => s.outlook === 'same')) return [];
  const free = jewels.find((slot) => !worn.some((s) => s.slot === slot));
  const out: [EquipSlot, string][] = free ? [[free, '착용 중인 주얼로 등록']] : [];
  if (worn[0]) out.push([worn[0].slot, `${worn[0].replaces[0]} 대신 등록`]);
  return out;
}

/** The registered slots with the first free jewel socket: nobody knows how many there are. */
export function shownSlots<T extends { slot: EquipSlot; item: unknown }>(all: T[]): T[] {
  const free = all.find((s) => jewels.includes(s.slot) && !s.item);
  return all.filter((s) => s.item || s === free || !jewels.includes(s.slot));
}

export const isJewel = (slot: EquipSlot) => jewels.includes(slot);

/** Equipment that no published price fits, so similar listings are looked up. */
export const pricedByListings = (item: Pick<Item, 'rarity' | 'identified' | 'goods' | 'class'>) =>
  item.rarity === 'rare' && item.identified && item.goods === null && !['lifeFlask', 'manaFlask', 'charm', 'other'].includes(item.class);

/** Where an item can be registered, with the button's words. */
export function equipChoices(itemClass: ItemClass, compared: SlotComparison[] = []): [EquipSlot, string][] {
  if (itemClass === 'jewel') return jewelChoices(compared);
  return slots[itemClass] ?? [['mainHand', '주무기로 등록']];
}

