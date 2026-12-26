import type { ListedItem } from './bindings/ListedItem';

const order = { high: 0, unknown: 1, some: 2, none: 3 };

/** What may sell comes first, the last copied before the others. What has a
    price instead of a verdict follows it. */
export function byDemand(items: ListedItem[]): ListedItem[] {
  const rank = ({ analysis: a }: ListedItem) => (a.resale ? order[a.resale.demand] : a.global ? 0.5 : 4);
  return items.toSorted((a, b) => rank(a) - rank(b));
}
