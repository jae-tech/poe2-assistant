// Asks the site's own character page for the characters it shows. The page
// signs its requests itself; nothing about the sign-in is read here.
(() => {
  const here = /^\/(\w\w\/)?my-account\/characters\/?$/.test(location.pathname);
  if (location.host !== $HOST || !here) return { state: 'elsewhere' };
  const kept = (window.__poe2Companion ??= { state: 'waiting', asked: false });
  if (kept.asked) return { state: kept.state, error: kept.error, read: kept.read };
  const app = document.querySelector('#app')?.__vue_app__;
  const store = app?.config.globalProperties.$pinia?._s.get('common.characters');
  if (!store) return { state: 'waiting' };
  kept.asked = true;
  (async () => {
    try {
      // The names under which the page itself makes these two requests.
      await store.loadCurrentCharacters('7ijg');
      const all = store.currentCharacters ?? [];
      const latest = store.latestCharacter?.name ?? null;
      const wanted = $NAMES;
      const worn = {};
      for (const c of all.filter((c) => c.name === latest || wanted.includes(c.name))) {
        worn[c.name] = (await store.loadCharacter('zQ1U', c.id))?.equipment ?? [];
      }
      kept.read = {
        latest,
        characters: all.map(({ name, class: className, level, league }) => ({ name, className, level, league })),
        worn,
      };
      kept.state = 'done';
    } catch (e) {
      kept.error = String(e?.message ?? e).slice(0, 200);
      kept.state = 'failed';
    }
  })();
  return { state: 'waiting' };
})();
