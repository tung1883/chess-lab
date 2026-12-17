// End-to-end check of the running app over the WebView2 debugging port.
// Start the app with WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333, then:
//   node tools/drive.mjs <screenshot dir> <pgn file of your games> <your name> <pgn to review>
import fs from "node:fs";

const [shots, mineFile, me, reviewFile] = process.argv.slice(2);
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function target() {
  for (let i = 0; i < 60; i++) {
    try {
      const list = await (await fetch(`http://127.0.0.1:${process.env.PORT || 9333}/json/list`)).json();
      const page = list.find((t) => t.type === "page" && /tauri\.localhost/.test(t.url));
      if (page) return page.webSocketDebuggerUrl;
    } catch {}
    await sleep(500);
  }
  throw new Error("the app did not open a debugging port");
}

const ws = new WebSocket(await target());
await new Promise((r) => ws.addEventListener("open", r));
let id = 0;
const waiting = new Map();
const problems = [];
ws.addEventListener("message", (e) => {
  const m = JSON.parse(e.data);
  if (m.id) waiting.get(m.id)?.(m);
  if (m.method === "Runtime.exceptionThrown") problems.push(m.params.exceptionDetails.exception?.description ?? m.params.exceptionDetails.text);
  if (m.method === "Runtime.consoleAPICalled" && m.params.type === "error") problems.push(m.params.args.map((a) => a.value ?? a.description).join(" "));
});
const send = (method, params = {}) =>
  new Promise((resolve, reject) => {
    const n = ++id;
    waiting.set(n, (m) => (m.error ? reject(new Error(method + ": " + m.error.message)) : resolve(m.result)));
    ws.send(JSON.stringify({ id: n, method, params }));
  });
await send("Runtime.enable");
await send("DOM.enable");

const js = async (expression) => {
  const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? expression);
  return r.result.value;
};
const main = "document.querySelector('main:not([hidden])')";
async function until(expression, label, seconds = 60) {
  const start = Date.now();
  while (!(await js(`!!(${expression})`))) {
    if (Date.now() - start > seconds * 1000) {
      await shot("failed");
      throw new Error("timed out waiting for " + label);
    }
    await sleep(100);
  }
  return ((Date.now() - start) / 1000).toFixed(1);
}
async function shot(name) {
  const r = await send("Page.captureScreenshot", { format: "png" });
  fs.writeFileSync(`${shots}/${name}.png`, Buffer.from(r.data, "base64"));
}
const mouse = (type, x, y) => send("Input.dispatchMouseEvent", { type, x, y, button: "left", buttons: type === "mouseReleased" ? 0 : 1, clickCount: 1 });
async function clickAt(x, y) {
  await mouse("mousePressed", x, y);
  await mouse("mouseReleased", x, y);
  await sleep(60);
}
async function click(text, scope = "document") {
  const box = await js(`(() => {
    const b = [...${scope}.querySelectorAll('button')].find((b) => b.offsetParent && b.textContent.trim().startsWith(${JSON.stringify(text)}));
    if (!b) return null; b.scrollIntoView({block: 'center'}); const r = b.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2];
  })()`);
  if (!box) throw new Error("no button " + text);
  await clickAt(...box);
}
/** Screen centre of a square on the first visible board, White at the bottom. */
async function at(square) {
  const file = square.charCodeAt(0) - 97, rank = +square[1] - 1;
  const r = await js(`(() => { const s = ${main}.querySelector('svg.board'); s.scrollIntoView({block: 'center'}); const r = s.getBoundingClientRect(); return [r.x, r.y, r.width]; })()`);
  return [r[0] + ((file + 0.5) / 8) * r[2], r[1] + ((7 - rank + 0.5) / 8) * r[2]];
}
async function drag(from, to) {
  const a = await at(from), b = await at(to);
  await mouse("mousePressed", ...a);
  await mouse("mouseMoved", (a[0] + b[0]) / 2, (a[1] + b[1]) / 2);
  await mouse("mouseMoved", ...b);
  await mouse("mouseReleased", ...b);
  await sleep(100);
}
const tap = async (from, to) => {
  await clickAt(...(await at(from)));
  await clickAt(...(await at(to)));
};
const fill = (selector, value) =>
  js(`(() => { const el = ${main}.querySelector(${JSON.stringify(selector)}); el.value = ${JSON.stringify(value)}; el.dispatchEvent(new Event('input', {bubbles: true})); })()`);
async function setFile(path) {
  const { root } = await send("DOM.getDocument", { depth: -1, pierce: true });
  const { nodeId } = await send("DOM.querySelector", { nodeId: root.nodeId, selector: "main:not([hidden]) input[type=file]" });
  await send("DOM.setFileInputFiles", { nodeId, files: [path] });
}
const text = () => js(`${main}.innerText`);
const report = (label, value) => console.log(`${label}: ${value}`);

await send("Page.reload");
await sleep(1500);
// explorer
report("start position loads (s)", await until(`${main}.querySelector('.orow:not(.head)') && ${main}.querySelector('.plan')`, "the explorer", 90));
await drag("e2", "e4");
await until(`[...${main}.querySelectorAll('.crumbs button')].some((b) => b.textContent === '1.e4')`, "dragged move");
report("drag e2-e4", "played");
await tap("c7", "c5");
await until(`[...${main}.querySelectorAll('.crumbs button')].some((b) => b.textContent === 'c5')`, "clicked move");
await until(`${main}.innerText.includes('Sicilian') && !${main}.innerText.includes('Looking')`, "the Sicilian");
report("click c7-c5", "played, position named");
for (const m of ["Nf3", "d6", "d4", "cxd4", "Nxd4", "Nf6", "Nc3", "a6"]) {
  await until(`!${main}.innerText.includes('Looking') && [...${main}.querySelectorAll('.orow b')].some((b) => b.textContent === ${JSON.stringify(m)})`, "move " + m);
  await js(`[...${main}.querySelectorAll('.orow')].find((r) => r.querySelector('b').textContent === ${JSON.stringify(m)}).click()`);
}
report("Najdorf (s)", await until(`${main}.innerText.includes('Najdorf') && !${main}.innerText.includes('Looking') && ${main}.querySelector('.plan')`, "the Najdorf"));
await until(`[...${main}.querySelectorAll('.row .big')].some((e) => /^[+-]/.test(e.textContent))`, "the engine evaluation");
await js(`${main}.querySelector('.plan').click()`);
await sleep(300);
await js("window.scrollTo(0,0)");
await shot("explorer");
await click("Two sides");
await sleep(300);
await shot("two-sides");
await click("Most-travelled road");
await click("Next move");
await until(`!${main}.innerText.includes('Looking')`, "road step");
await js("window.scrollTo(0,0)");
await shot("road");
report("views", "board, two sides, road");

// position search
await click("Position search", "document.querySelector('header')");
await fill("input[placeholder=FEN]", "r1bqk2r/2ppbppp/p1n2n2/1p2p3/4P3/1B3N2/PPPP1PPP/RNBQR1K1 b kq - 1 7");
await click("Load FEN", main);
await sleep(300);
await click("Search", main);
report("position search (s)", await until(`${main}.querySelector('.grow')`, "search results"));
report("games found", await js(`[...${main}.querySelectorAll('.panel b')].map((b) => b.textContent).find((t) => t.includes('games'))`));
await js(`${main}.querySelector('.grow').click()`);
await until(`${main}.innerText.includes('Copy PGN')`, "an opened game");
await click("▶", main);
await js("window.scrollTo(0,0)");
await shot("search");
await click("Close", main);

// board editor and promotion
await click("Edit board", main);
await click("Clear board", main);
for (const [piece, square] of [["K", "e1"], ["k", "e8"], ["P", "a7"]]) {
  await js(`${main}.querySelector('button.piece[aria-label="${piece}"]').click()`);
  await clickAt(...(await at(square)));
}
// the editor keeps the side to move of the position it started from
await js(`(() => { const s = [...${main}.querySelectorAll('select')].find((s) => [...s.options].some((o) => o.value === 'w')); s.value = 'w'; s.dispatchEvent(new Event('change', {bubbles: true})); })()`);
await click("Use this position", main);
await sleep(400);
await drag("a7", "a8");
await until(`${main}.querySelector('.promote')`, "the promotion picker");
await shot("promotion");
await js(`${main}.querySelector('.promote button[aria-label="Promote to n"]').click()`);
await until(`${main}.innerText.includes('a8=N')`, "the underpromotion");
report("editor and promotion", "a8=N played");

// game review
await click("Game review", "document.querySelector('header')");
await fill("textarea", fs.readFileSync(reviewFile, "utf8"));
await until(`[...${main}.querySelectorAll('button')].some((b) => b.textContent === 'Analyse' && !b.disabled)`, "the PGN to be read");
await click("Analyse", main);
report("review (s)", await until(`${main}.querySelector('.moves') || ${main}.querySelector('.error')`, "the review", 400));
report("accuracy", await js(`[...${main}.querySelectorAll('.pl')].map((e) => e.innerText.replace(/\\s+/g, ' ')).join(' | ')`));
report("key moments", await js(`[...${main}.querySelectorAll('.panel')].find((p) => p.innerText.startsWith('Key moments'))?.innerText.replace(/\\s+/g, ' ')`));
await js(`[...${main}.querySelectorAll('.panel')].find((p) => p.innerText.startsWith('Key moments'))?.querySelector('button:last-of-type')?.click()`);
await sleep(300);
await js("window.scrollTo(0,0)");
await shot("review");

// leaks
await click("My leaks", "document.querySelector('header')");
await fill("input.short", me);
await setFile(mineFile);
await until(`[...${main}.querySelectorAll('button')].some((b) => b.textContent === 'Find my leaks' && !b.disabled)`, "the games file");
await click("Find my leaks", main);
report("leaks (s)", await until(`${main}.querySelector('.plan') || ${main}.querySelector('.error') || ${main}.innerText.includes('No move you repeated')`, "leaks", 400));
report("top leak", await js(`(${main}.querySelector('.side .big') || ${main}.querySelector('.error'))?.textContent`));
await js("window.scrollTo(0,0)");
await shot("leaks");
await click("See the plans here", main);
await until(`${main}.querySelector('.crumbs') && ${main}.querySelector('.orow:not(.head)')`, "the explorer from a leak");
report("leak opens in explorer", await js(`[...${main}.querySelectorAll('.crumbs button')].map((b) => b.textContent).join(' ')`));

await click("Settings", "document.querySelector('header')");
await sleep(500);
await shot("settings");
report("settings", (await text()).replace(/\s+/g, " ").slice(-160));
report("script errors", problems.length ? problems.join("\n") : "none");
process.exit(0);
