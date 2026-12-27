// Asks the trade site, from its own page, for everything one seller has in
// public stash tabs. The page's sign-in goes with the requests by itself;
// nothing about it is read here. Slower than the site allows, on purpose.
(() => {
  const here = /^\/(\w\w\/)?trade(\/|$)/.test(location.pathname);
  if (location.host !== $HOST || !here || document.readyState !== 'complete') return { state: 'elsewhere' };
  const kept = (window.__poe2Stash ??= { state: 'new' });
  if (kept.state !== 'new') {
    const { state, error, found, total, pause, items, league } = kept;
    return { state, error, found, total, pause: Math.max(0, Math.ceil(((pause ?? 0) - Date.now()) / 1000)), items, league };
  }
  Object.assign(kept, { state: 'working', found: 0, total: 0 });

  const account = $ACCOUNT;
  const wantedLeague = $LEAGUE;
  const FEW = 10; // The site gives at most this many items at once.
  const MOST_SEARCHES = 25;
  const LONGEST_PAUSE = 330;

  // The page's own requests tell where the site keeps them now.
  const asked = performance.getEntriesByType('resource').map((r) => new URL(r.name, location.href));
  const own = asked.find((u) => u.origin === location.origin && /\/api\/trade\w*\//.test(u.pathname));
  const api = own?.pathname.match(/^.*?\/api\/trade\w*(?=\/)/)[0] ?? '/api/trade2';

  class Problem extends Error {
    constructor(state, message) {
      super(message);
      this.state = state;
    }
  }
  async function rest(seconds) {
    if (!(seconds > 0)) return;
    if (seconds > LONGEST_PAUSE) throw new Problem('limited', String(Math.ceil(seconds / 60)));
    kept.pause = Date.now() + seconds * 1000;
    await new Promise((done) => setTimeout(done, seconds * 1000));
  }

  // "5:10:60,15:60:300" is 5 requests in 10 seconds or a block of 60. The
  // state has the same form with the requests so far. One request is always
  // left for the player's own searches.
  function pauseAfter(headers) {
    let pause = 0;
    for (const rule of (headers.get('x-rate-limit-rules') ?? '').split(',').map((r) => r.trim()).filter(Boolean)) {
      const read = (name) => (headers.get(name) ?? '').split(',').map((p) => p.split(':').map(Number));
      const limits = read(`x-rate-limit-${rule}`);
      read(`x-rate-limit-${rule}-state`).forEach(([used, , blocked], i) => {
        const [most, period] = limits[i] ?? [];
        if (blocked > 0) pause = Math.max(pause, blocked);
        if (used >= most - 1) pause = Math.max(pause, period);
      });
    }
    return pause;
  }
  // Searching and fetching have limits of their own.
  const pauses = {};
  async function ask(kind, path, body) {
    for (let again = 0; ; again++) {
      await rest(pauses[kind]);
      pauses[kind] = 0;
      const answer = await fetch(`${api}/${path}`, {
        method: body ? 'POST' : 'GET',
        headers: { Accept: 'application/json', ...(body && { 'Content-Type': 'application/json' }) },
        body: body && JSON.stringify(body)
      });
      if (answer.status === 429 && again < 2) {
        pauses[kind] = Number(answer.headers.get('retry-after')) || 60;
        continue;
      }
      pauses[kind] = pauseAfter(answer.headers);
      if (answer.status === 429) throw new Problem('limited', '5');
      if (answer.status === 401 || answer.status === 403) throw new Problem('locked', String(answer.status));
      const json = await answer.json().catch(() => null);
      if (!answer.ok || !json) throw new Problem('failed', `${kind} ${answer.status} ${json?.error?.message ?? ''}`.trim());
      return json;
    }
  }

  async function findLeague() {
    const same = (a, b) => String(a).toLowerCase() === String(b).toLowerCase();
    const all = await ask('leagues', 'data/leagues').then(
      (a) => a.result ?? [],
      () => []
    );
    const ours = all.filter((l) => !l.realm || l.realm === 'poe2');
    const found = ours.find((l) => same(l.id, wantedLeague) || same(l.text, wantedLeague));
    return found?.id ?? (wantedLeague || ours[0]?.id);
  }

  // One search only gives the first hundred, so a full one is asked again in
  // narrower parts.
  const RARITIES = ['rare', 'unique', 'magic', 'normal'].map((option) => ({ rarity: { option } }));
  const KINDS = ['armour', 'weapon', 'accessory', 'jewel', 'flask', 'currency', 'map'].map((option) => ({ category: { option } }));
  const LEVELS = [[1, 64], [65, 74], [75, 79], [80, 81], [82, 100]].map(([min, max]) => ({ ilvl: { min, max } }));
  const PARTS = [RARITIES, KINDS, LEVELS];

  async function run() {
    const league = await findLeague();
    kept.league = league;
    const path = `search/poe2/${encodeURIComponent(league)}`;
    const seen = new Map();
    let searches = 0;
    let waiting = [{ type: {}, depth: 0 }];
    while (waiting.length && searches < MOST_SEARCHES) {
      const { type, depth } = waiting.shift();
      searches++;
      const query = {
        status: { option: 'any' },
        stats: [{ type: 'and', filters: [] }],
        filters: {
          trade_filters: { filters: { account: { input: account }, sale_type: { option: 'any' } } },
          ...(depth && { type_filters: { filters: type } })
        }
      };
      let answer;
      try {
        answer = await ask('search', path, { query, sort: { price: 'asc' } });
      } catch (e) {
        // A part the site does not know must not lose the others.
        if (depth && e.state === 'failed') continue;
        throw e;
      }
      const ids = answer.result ?? [];
      if (!depth) kept.total = answer.total ?? ids.length;
      for (const id of ids) if (!seen.has(id)) seen.set(id, answer.id);
      if ((answer.total ?? 0) > ids.length && depth < PARTS.length) {
        waiting.push(...PARTS[depth].map((part) => ({ type: { ...type, ...part }, depth: depth + 1 })));
      }
      if (seen.size >= kept.total) break;
    }

    // Ids are asked for with the search that found them.
    const bySearch = Map.groupBy([...seen], ([, search]) => search);
    const items = [];
    const mine = account.toLowerCase();
    for (const [search, pairs] of bySearch) {
      const ids = pairs.map(([id]) => id);
      for (let i = 0; i < ids.length; i += FEW) {
        const few = ids.slice(i, i + FEW).join(',');
        const answer = await ask('fetch', `fetch/${few}?query=${encodeURIComponent(search)}`);
        for (const one of answer.result ?? []) {
          if (!one?.item) continue;
          // If the site ignored the filter these would be somebody else's.
          const name = one.listing?.account?.name;
          const same = !name || name.toLowerCase() === mine || mine.startsWith(`${name.toLowerCase()}#`);
          if (!same) throw new Problem('failed', 'other seller');
          const { extended, ...item } = one.item;
          items.push({ item, tab: one.listing?.stash?.name ?? null });
        }
        kept.found = items.length;
      }
    }
    kept.items = items;
  }
  run().then(
    () => (kept.state = 'done'),
    (e) => {
      kept.error = String(e?.message ?? e).slice(0, 200);
      kept.state = e?.state ?? 'failed';
      // After the player signed in or answered a check the page may stay.
      if (kept.state === 'locked') setTimeout(() => (kept.state = 'new'), 8000);
    }
  );
  return { state: 'working', found: 0, total: 0, pause: 0 };
})();
