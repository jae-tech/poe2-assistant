import type { Analysis } from './bindings/Analysis';
import type { ListedItem } from './bindings/ListedItem';
import type { StashItem } from './bindings/StashItem';

const order = { high: 0, unknown: 1, some: 2, none: 3 };

/** What may sell comes first, the last copied before the others. What has a
    price instead of a verdict follows it. */
export function byDemand(items: ListedItem[]): ListedItem[] {
  const rank = ({ analysis: a }: ListedItem) => (a.resale ? order[a.resale.demand] : a.global ? 0.5 : 4);
  return items.toSorted((a, b) => rank(a) - rank(b));
}

const DIVINE = '신성한 오브';
/** Only for the order, when the stash holds no divine orb whose price tells. */
const USUAL_RATE = 300;

/** Prices are told in divine orbs from one upwards and in exalted orbs below. */
function worthIn(items: StashItem[]) {
  const orb = items.find((i) => i.analysis.item.base === DIVINE);
  const rate = orb?.analysis.global?.amount ?? USUAL_RATE;
  return ({ analysis: { global: g }, count }: StashItem) => (g ? g.amount * count * (g.currency === DIVINE ? rate : 1) : 0);
}

const hasMods = (a: Analysis) => a.item.identified && a.item.mods.length > 0;

/** The whole stash: what to look up on the trade site, what has a price by the
    dearest first, and everything else. */
export function sortStash(items: StashItem[]) {
  const worth = worthIn(items);
  const sell = items.filter((i) => i.analysis.resale?.demand === 'high');
  const priced = items.filter((i) => !i.analysis.resale && i.analysis.global).toSorted((a, b) => worth(b) - worth(a));
  const taken = new Set([...sell, ...priced]);
  const rest = items.filter((i) => !taken.has(i));
  const rank = ({ analysis: a }: StashItem) => (a.resale ? order[a.resale.demand] : hasMods(a) ? 4 : 5);
  return { sell, priced, rest: rest.toSorted((a, b) => rank(a) - rank(b)) };
}
