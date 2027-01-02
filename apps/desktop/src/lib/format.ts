import type { Estimate } from './bindings/Estimate';
import type { GlobalPrice } from './bindings/GlobalPrice';
import type { ModLine } from './bindings/ModLine';
import type { StatDelta } from './bindings/StatDelta';

/** At most one decimal, and none when it is zero. */
export function num(n: number): string {
  return n.toLocaleString('ko-KR', { maximumFractionDigits: 1 });
}

/** A price. Cheap things cost a fraction of the smallest currency. */
export function price(p: Pick<GlobalPrice, 'amount' | 'currency'>): string {
  const maximumFractionDigits = p.amount < 1 ? 2 : 1;
  return `${p.amount.toLocaleString('ko-KR', { maximumFractionDigits })} ${p.currency}`;
}

/** What sellers ask, from the lower to the higher end. */
export function asking(e: Pick<Estimate, 'low' | 'high' | 'currency'>): string {
  const low = price({ amount: e.low, currency: '' }).trim();
  const high = price({ amount: e.high, currency: '' }).trim();
  return `${low === high ? low : `${low}~${high}`} ${e.currency}`;
}

export function signed(n: number): string {
  const text = num(Math.abs(n));
  if (text === '0') return '0';
  return (n > 0 ? '+' : '−') + text;
}

export function statValue(d: Pick<StatDelta, 'percent'>, n: number): string {
  return num(n) + (d.percent ? '%' : '');
}

/** Where the roll sits in its range, from 0 to 1, or null without a range. */
export function rollPosition(line: Pick<ModLine, 'values'>): number | null {
  const spots = line.values.flatMap((v) =>
    v.min !== null && v.max !== null && v.max > v.min ? [(v.value - v.min) / (v.max - v.min)] : []
  );
  if (!spots.length) return null;
  const mean = spots.reduce((a, b) => a + b, 0) / spots.length;
  return Math.min(1, Math.max(0, mean));
}

export function when(seconds: number): string {
  return new Date(seconds * 1000).toLocaleString('ko-KR', {
    month: 'long',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit'
  });
}

/** The value of a number box: empty or broken input means "not entered". */
export function entered(value: unknown): number | null {
  return typeof value === 'number' && Number.isFinite(value) ? Math.trunc(value) : null;
}
