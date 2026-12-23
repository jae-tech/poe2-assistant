// Tells how much room the page takes and how much it has. A page that locks
// scrolling although it does not fit gets its scroll bars back.
(() => {
  const root = document.scrollingElement ?? document.documentElement;
  let right = root.scrollWidth;
  let bottom = root.scrollHeight;
  for (const e of document.querySelectorAll('button, a, input, [role=button]')) {
    const box = e.getBoundingClientRect();
    // Menus parked beside the page are not part of it.
    if (!box.width || !box.height || box.left >= innerWidth * 1.5) continue;
    right = Math.max(right, box.right + scrollX);
    bottom = Math.max(bottom, box.bottom + scrollY);
  }
  if (right > innerWidth + 1 || bottom > innerHeight + 1) {
    for (const e of [document.documentElement, document.body]) {
      if (e && getComputedStyle(e).overflow.includes('hidden')) {
        e.style.setProperty('overflow', 'auto', 'important');
      }
    }
  }
  return {
    page: location.host + location.pathname,
    room: [document.documentElement.clientWidth || innerWidth, innerHeight],
    needs: [right, bottom],
  };
})();
