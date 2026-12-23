import type { Action } from './bindings/Action';
import type { Demand } from './bindings/Demand';
import type { EquipSlot } from './bindings/EquipSlot';
import type { ItemClass } from './bindings/ItemClass';
import type { ModOrigin } from './bindings/ModOrigin';
import type { Outlook } from './bindings/Outlook';
import type { Rarity } from './bindings/Rarity';
import type { Risk } from './bindings/Risk';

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

/** Where an item can be registered, with the button's words. */
export function equipChoices(itemClass: ItemClass): [EquipSlot, string][] {
  return slots[itemClass] ?? [['mainHand', '주무기로 등록']];
}

