import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import source from '../../src-tauri/src/stash.js?raw';

const HOST = 'poe2.kakaogames.com';
const script = source
  .replace('$HOST', JSON.stringify(HOST))
  .replace('$ACCOUNT', JSON.stringify('Me#1234'))
  .replace('$LEAGUE', JSON.stringify('standard'));

type Item = { rarity: string; category: string; ilvl: number };
type Asked = { at: number; path: string; body?: any };

/** A trade site that gives at most `cap` ids, like the real one. */
function site(items: Item[], { cap = 100, limits = '', seller = 'Me#1234', refuse = 0 } = {}) {
  const asked: Asked[] = [];
  const times: number[] = [];
  const fetch = async (path: string, init: { body?: string }) => {
    const body = init.body && JSON.parse(init.body);
    asked.push({ at: Date.now(), path, body });
    if (refuse && asked.length > 1) return new Response('{}', { status: refuse });
    const headers: Record<string, string> = {};
    if (path.includes('/data/leagues')) {
      return Response.json({ result: [{ id: 'Standard', realm: 'poe2', text: '스탠다드' }] });
    }
    if (path.includes('/fetch/')) {
      const ids = path.split('/fetch/')[1]!.split('?')[0]!.split(',');
      expect(ids.length).toBeLessThanOrEqual(10);
      return Response.json({ result: ids.map((id) => ({ id, listing: { account: { name: seller }, stash: { name: '팔 것' } }, item: { typeLine: id, extended: {} } })) });
    }
    if (limits) {
      times.push(Date.now());
      const parts = limits.split(',').map((l) => l.split(':').map(Number) as [number, number, number]);
      const used = parts.map(([, period]) => times.filter((t) => t > Date.now() - period * 1000).length);
      headers['x-rate-limit-rules'] = 'Ip';
      headers['x-rate-limit-ip'] = limits;
      headers['x-rate-limit-ip-state'] = parts.map(([, period], i) => `${used[i]}:${period}:0`).join(',');
      if (parts.some(([most], i) => used[i]! > most)) throw new Error('over the limit');
    }
    const type = body.query.filters.type_filters?.filters ?? {};
    const all = items
      .map((item, i) => ({ ...item, id: `i${i}` }))
      .filter((i) => (!type.rarity || i.rarity === type.rarity.option) && (!type.category || i.category === type.category.option))
      .filter((i) => !type.ilvl || (i.ilvl >= type.ilvl.min && i.ilvl <= type.ilvl.max));
    return Response.json({ id: `q${asked.length}`, total: all.length, result: all.slice(0, cap).map((i) => i.id) }, { headers });
  };
  vi.stubGlobal('window', {});
  vi.stubGlobal('document', { readyState: 'complete' });
  vi.stubGlobal('location', { host: HOST, pathname: '/trade/search/poe2/Standard', href: `https://${HOST}/trade`, origin: `https://${HOST}` });
  vi.stubGlobal('performance', { getEntriesByType: () => [] });
  vi.stubGlobal('fetch', fetch);
  return asked;
}

const look = () => (0, eval)(script);
async function finish() {
  look();
  for (let i = 0; i < 700; i++) {
    await vi.advanceTimersByTimeAsync(1000);
    const now = look();
    if (now.state !== 'working') return now;
  }
  throw new Error('never finished');
}

beforeEach(() => void vi.useFakeTimers());
afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

const many = (n: number, of: Partial<Item> = {}) => Array.from({ length: n }, (_, i) => ({ rarity: 'rare', category: 'armour', ilvl: 60 + (i % 25), ...of }));

test('a small stash takes one search for the seller, priced or not', async () => {
  const asked = site(many(23));
  const done = await finish();
  expect(done).toMatchObject({ state: 'done', total: 23, found: 23, league: 'Standard' });
  expect(done.items[0]).toEqual({ item: { typeLine: 'i0' }, tab: '팔 것' });
  const searches = asked.filter((a) => a.body);
  expect(searches).toHaveLength(1);
  expect(searches[0]!.path).toBe('/api/trade2/search/poe2/Standard');
  expect(searches[0]!.body.query.filters.trade_filters.filters).toEqual({ account: { input: 'Me#1234' }, sale_type: { option: 'any' } });
});

test('a full stash is asked for in parts until all of it is there', async () => {
  site([...many(180), ...many(90, { rarity: 'unique' }), ...many(60, { rarity: 'normal', category: 'currency', ilvl: 0 }), ...many(80, { category: 'weapon' })]);
  const done = await finish();
  expect(done).toMatchObject({ state: 'done', total: 410, found: 410 });
  expect(new Set(done.items.map((i: any) => i.item.typeLine)).size).toBe(410);
});

test('it never asks faster than the site allows', async () => {
  const asked = site(many(1500), { limits: '5:10:60,15:60:300,30:300:1800' });
  const done = await finish();
  expect(done.state).toBe('done');
  expect(done.found).toBeLessThan(done.total);
  expect(asked.filter((a) => a.body).length).toBeLessThanOrEqual(25);
});

test('the page says where its requests go', async () => {
  const asked = site(many(1));
  vi.stubGlobal('performance', { getEntriesByType: () => [{ name: `https://${HOST}/api/trade3/data/items` }] });
  await finish();
  expect(asked[0]!.path).toBe('/api/trade3/data/leagues');
});

test('items of another seller are refused', async () => {
  site(many(3), { seller: 'Other#1' });
  expect(await finish()).toMatchObject({ state: 'failed', error: 'other seller' });
});

test('without a sign-in it waits for the player and tries again', async () => {
  const asked = site(many(3), { refuse: 403 });
  expect((await finish()).state).toBe('locked');
  const before = asked.length;
  await vi.advanceTimersByTimeAsync(9000);
  look();
  await vi.advanceTimersByTimeAsync(100);
  expect(asked.length).toBeGreaterThan(before);
});

test('it leaves every other page alone', () => {
  const asked = site(many(3));
  vi.stubGlobal('location', { host: 'accounts.kakao.com', pathname: '/trade' });
  expect(look()).toEqual({ state: 'elsewhere' });
  expect(asked).toHaveLength(0);
});
