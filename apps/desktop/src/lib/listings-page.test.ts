import { afterEach, beforeEach, expect, test, vi } from 'vitest';
import source from '../../src-tauri/src/listings.js?raw';

const HOST = 'poe2.kakaogames.com';
const script = source.replace('$HOST', JSON.stringify(HOST));
const asked: string[] = [];

const one = (id: string, seller: string, amount: number | null) => ({
  id,
  listing: { account: { name: seller }, price: amount === null ? null : { type: '~price', amount, currency: 'exalted' } },
  item: { typeLine: id, extended: { mods: [] } }
});
const result = [one('a', 'Kim#1', 5), one('b', 'Kim#1', 7), one('c', 'Lee#2', 9), one('d', 'Lee#2', null)];

/** An `XMLHttpRequest` that answers at once. */
class Xhr extends EventTarget {
  status = 200;
  responseType = '';
  responseText = '';
  open(_method: string, address: string) {
    asked.push(address);
  }
  send() {
    this.responseText = JSON.stringify({ result });
    this.dispatchEvent(new Event('load'));
  }
}

function load(host = HOST) {
  const window: any = {
    fetch: async (address: string) => {
      asked.push(address);
      return Response.json(address.includes('/fetch/') ? { result } : { id: 'q', result: ['a'] });
    },
    XMLHttpRequest: class extends Xhr {}
  };
  vi.stubGlobal('window', window);
  vi.stubGlobal('location', { host, href: `https://${host}/trade/search/poe2/A`, origin: `https://${host}` });
  (0, eval)(script);
  return window;
}
const kept = (w: any) => [...w.__poe2Listings.listings.values()];

beforeEach(() => void (asked.length = 0));
afterEach(() => vi.unstubAllGlobals());

test('what the page fetches is kept without names, and nothing more is asked for', async () => {
  const w = load();
  const answer = await w.fetch('/api/trade2/fetch/a,b,c,d?query=q');
  // The page still gets its own answer.
  expect((await answer.json()).result).toHaveLength(4);
  await vi.waitFor(() => expect(kept(w)).toHaveLength(3));
  expect(kept(w).map((l) => [l.id, l.seller, l.amount])).toEqual([['a', 0, 5], ['b', 0, 7], ['c', 1, 9]]);
  expect(JSON.stringify(kept(w))).not.toMatch(/Kim|Lee|extended/);
  expect(asked).toEqual(['/api/trade2/fetch/a,b,c,d?query=q']);
});

test('an older way of asking works too', () => {
  const w = load();
  const ask = new w.XMLHttpRequest();
  ask.open('GET', `https://${HOST}/api/trade2/fetch/a`);
  ask.send();
  expect(kept(w)).toHaveLength(3);
});

test('a new search on the page starts over', async () => {
  const w = load();
  await w.fetch('/api/trade2/fetch/a');
  await vi.waitFor(() => expect(kept(w)).toHaveLength(3));
  const before = w.__poe2Listings.version;
  await w.fetch('/api/trade2/search/poe2/A');
  expect(kept(w)).toHaveLength(0);
  expect(w.__poe2Listings.version).toBeGreaterThan(before);
});

test('other sites and other answers are left alone', async () => {
  expect(load('accounts.kakao.com').__poe2Listings).toBeUndefined();
  const w = load();
  await w.fetch('https://elsewhere.example/api/trade2/fetch/a');
  await w.fetch('/api/profile');
  await new Promise((done) => setTimeout(done, 5));
  expect(kept(w)).toHaveLength(0);
});
