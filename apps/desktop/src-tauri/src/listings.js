// Runs before the trade site's own scripts, in the windows that show the site
// to the player. It keeps a copy of the listings that the page itself asked
// for and shows. It asks the site for nothing, and sends nothing anywhere.
(() => {
  if (location.host !== $HOST || window.__poe2Listings) return;
  const MOST = 200;
  const kept = (window.__poe2Listings = { version: 0, listings: new Map(), sellers: new Map() });

  const path = (address) => {
    try {
      const url = new URL(address, location.href);
      return url.origin === location.origin ? url.pathname : '';
    } catch {
      return '';
    }
  };
  const isSearch = (at) => /\/api\/trade\w*\/search\//.test(at);
  const isFetch = (at) => /\/api\/trade\w*\/fetch\//.test(at);

  function began(at) {
    if (!isSearch(at)) return;
    kept.listings.clear();
    kept.version++;
  }
  function keep(answer) {
    for (const one of answer?.result ?? []) {
      const price = one?.listing?.price;
      if (!one?.item || !one.id || !(price?.amount > 0) || !price.currency) continue;
      if (kept.listings.size >= MOST) break;
      // Who sells it only matters to tell two sellers apart.
      const name = one.listing.account?.name ?? one.id;
      if (!kept.sellers.has(name)) kept.sellers.set(name, kept.sellers.size);
      const { extended, ...item } = one.item;
      kept.listings.set(one.id, { id: one.id, seller: kept.sellers.get(name), amount: price.amount, currency: price.currency, item });
    }
    kept.version++;
  }
  const quietly = (work) => {
    // The page must work the same whatever goes wrong here.
    try {
      work();
    } catch {}
  };

  const ask = window.fetch;
  if (ask) {
    window.fetch = function (...args) {
      const at = path(args[0]?.url ?? args[0]);
      quietly(() => began(at));
      const answer = ask.apply(this, args);
      if (isFetch(at)) {
        answer
          .then((a) => (a.ok ? a.clone().json() : null))
          .then((json) => quietly(() => keep(json)))
          .catch(() => {});
      }
      return answer;
    };
  }
  const open = window.XMLHttpRequest?.prototype.open;
  if (open) {
    window.XMLHttpRequest.prototype.open = function (method, address, ...rest) {
      const at = path(address);
      quietly(() => began(at));
      if (isFetch(at)) {
        this.addEventListener('load', () =>
          quietly(() => {
            if (this.status !== 200) return;
            keep(this.responseType === 'json' ? this.response : JSON.parse(this.responseText));
          })
        );
      }
      return open.call(this, method, address, ...rest);
    };
  }
})();
