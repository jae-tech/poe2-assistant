// node overlay-page.mjs "<expression>" [page]: evaluates it on the overlay's
// page, or on another one such as `hint` or `main`.
// `at(text)` is the middle of a button, in screen pixels from the window's corner.
const helpers = `
  const middle = (e) => { const r = e.getBoundingClientRect(), d = devicePixelRatio; return [(r.x + r.width / 2) * d, (r.y + r.height / 2) * d].map(Math.round).join(' '); };
  const at = (text) => middle([...document.querySelectorAll('button')].find((b) => b.textContent.trim().startsWith(text)));
`;
const pages = await (await fetch('http://127.0.0.1:9222/json')).json();
const name = process.argv[3] ?? 'overlay';
const path = name === 'main' ? '/' : `/${name}`;
const page = pages.find((p) => p.type === 'page' && new URL(p.url).pathname === path);
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((ok, no) => ((socket.onopen = ok), (socket.onerror = no)));
const answer = new Promise((ok) => (socket.onmessage = (m) => ok(JSON.parse(m.data))));
socket.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression: `{ ${helpers} ${process.argv[2]} }`, returnByValue: true, awaitPromise: true } }));
const { result } = await answer;
socket.close();
if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
console.log(result.result.value);
