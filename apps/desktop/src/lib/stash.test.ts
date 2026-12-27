import { expect, test } from 'vitest';
import type { ListedItem } from './bindings/ListedItem';
import type { StashItem } from './bindings/StashItem';
import { byDemand, sortStash } from './stash.ts';

const item = (key: string, demand: string | null, global: object | null = null) =>
  ({ analysis: { itemKey: key, resale: demand && { demand }, global } }) as unknown as ListedItem;

test('what may sell comes first and equals keep their order', () => {
  const copied = [item('a', 'none'), item('b', 'some'), item('c', 'high'), item('d', null, {}), item('e', null), item('f', 'high')];
  expect(byDemand(copied).map((i) => i.analysis.itemKey)).toEqual(['c', 'f', 'd', 'b', 'a', 'e']);
});

test('the stash is told apart by what to do with it', () => {
  const at = (id: number, demand: string | null, global: object | null = null, count = 1) =>
    ({ id, count, analysis: { item: { identified: true, mods: [] }, resale: demand && { demand }, global } }) as unknown as StashItem;
  const exalted = (amount: number) => ({ amount, currency: '엑잘티드 오브' });
  const { sell, priced, rest } = sortStash([
    at(1, 'none'),
    at(2, null, exalted(3), 10),
    at(3, 'high'),
    at(4, null, { amount: 1, currency: '신성한 오브' }),
    at(5, null),
    at(6, 'some'),
    at(7, null, exalted(5))
  ]);
  expect([sell, priced, rest].map((l) => l.map((i) => i.id))).toEqual([[3], [4, 2, 7], [6, 1, 5]]);
});

test('a stack of divine orbs is worth more than one dear unique', () => {
  const at = (id: number, base: string, amount: number, currency: string, count: number) =>
    ({ id, count, analysis: { item: { base, identified: true, mods: [] }, resale: null, global: { amount, currency } } }) as unknown as StashItem;
  const { priced } = sortStash([at(1, '반지', 1.5, '신성한 오브', 1), at(2, '신성한 오브', 310, '엑잘티드 오브', 4)]);
  expect(priced.map((i) => i.id)).toEqual([2, 1]);
});
