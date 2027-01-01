// node update-page.mjs turn-off|check|install|start-with-windows
// Uses the pages of the running app, started with a debugging port.
const steps = {
  'turn-off': `(() => { const box = $('input[type=checkbox]'); if (!box) return false; if (box.checked) box.click(); return !box.checked; })()`,
  check: `!!button("지금 설치하고 다시 시작") || (press("업데이트 확인"), false)`,
  install: `press('지금 설치하고 다시 시작')`,
  'start-with-windows': `(() => { const box = $('input[type=checkbox]'); if (!box) return false; if (!box.checked) box.click(); return box.checked; })()`
};
const helpers = `
  const $ = (s) => document.querySelector('main ' + s);
  const button = (text) => [...document.querySelectorAll('main button')].find((b) => b.textContent.trim() === text && !b.disabled);
  const press = (text) => { const b = button(text); b?.click(); return !!b; };
`;
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const step = steps[process.argv[2]];
const path = process.argv[2] === 'start-with-windows' ? '/settings/startup' : '/updates';

async function target() {
  const pages = await (await fetch('http://127.0.0.1:9222/json')).json();
  return pages.find((p) => p.type === 'page' && p.url.includes('tauri.localhost') && !/\/(overlay|hint|map)\b/.test(p.url));
}

async function evaluate(expression) {
  const page = await target();
  const socket = new WebSocket(page.webSocketDebuggerUrl);
  await new Promise((ok, no) => ((socket.onopen = ok), (socket.onerror = no)));
  const answer = new Promise((ok) => (socket.onmessage = (m) => ok(JSON.parse(m.data))));
  socket.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression, returnByValue: true } }));
  const { result } = await answer;
  socket.close();
  if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
  return result.result.value;
}

let last;
for (let i = 0; i < 40; i++) {
  try {
    const open = await evaluate(`location.pathname === '${path}' || ((location.pathname = '${path}'), false)`);
    if (open && (await evaluate(`{ ${helpers} ${step} }`))) {
      // Long enough for the app to store a choice.
      await wait(1000);
      console.log(`ok: ${process.argv[2]}`);
      process.exit(0);
    }
  } catch (e) {
    last = e;
  }
  await wait(1500);
}
console.error(last ?? (await evaluate('document.body.innerText')));
process.exit(1);
