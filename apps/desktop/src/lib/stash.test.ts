import { expect, test } from 'vitest';
import type { ListedItem } from './bindings/ListedItem';
import { byDemand } from './stash.ts';

const item = (key: string, demand: string | null, global: object | null = null) =>
  ({ analysis: { itemKey: key, resale: demand && { demand }, global } }) as unknown as ListedItem;

test('what may sell comes first and equals keep their order', () => {
  const copied = [item('a', 'none'), item('b', 'some'), item('c', 'high'), item('d', null, {}), item('e', null), item('f', 'high')];
  expect(byDemand(copied).map((i) => i.analysis.itemKey)).toEqual(['c', 'f', 'd', 'b', 'a', 'e']);
});
