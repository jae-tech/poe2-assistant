// Looks twice a second, for 20 seconds, for the first visible button on the
// list and presses it once. Reads nothing else from the page.
(() => {
  const host = location.hostname;
  const visible = (e) => e.getClientRects().length > 0;
  const find = (selector) => [...document.querySelectorAll(selector)].filter(visible);
  const label = $LABEL;
  let tries = 0;
  const timer = setInterval(() => {
    if (location.hostname !== host || ++tries > 40) return clearInterval(timer);
    if ($CLOSE) find($CLOSE)[0]?.click();
    for (const selector of $BUTTONS) {
      const button = find(selector).find((e) => !label || e.innerText.replace(/\s+/g, '') === label);
      if (!button) continue;
      clearInterval(timer);
      return button.click();
    }
  }, 500);
})();
