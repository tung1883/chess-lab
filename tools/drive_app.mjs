// End-to-end check of the app over the WebView2 debugging port.
// Start the app with WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333 (npx tauri dev), then:
//   node tools/drive_app.mjs <screenshot dir> <pgn of your games> <your user name>
import { connect, sleep } from "./cdp.mjs";

const [shots, mineFile, me] = process.argv.slice(2);
const t = await connect(shots);
const { js, main, until, click, key, shot, nav, send, mouse } = t;
const report = (label, value) => console.log(`${label}: ${value}`);
const text = () => js(`${main}.innerText`);
const full = (e) => js(`document.querySelector(${JSON.stringify(e)})?.innerText ?? ''`);

await send("Page.reload");
await sleep(2500);

// ---- Explorer ----
report("explorer loads (s)", await until(`${main}.querySelector('.row')`, "the move table", 90));
await until(`${main}.querySelector('.evnum')?.textContent.trim()`, "the evaluation", 60);
report("evaluation under the bar", await js(`${main}.querySelector('.evnum').textContent`));
await js(`[...${main}.querySelectorAll('.row')].find((r) => r.querySelector('b').textContent === 'e4').click()`);
await until(`${main}.querySelector('.mv[aria-current=step]')?.textContent === 'e4'`, "the move e4 in the record");
report("click a next move", "e4 played and recorded");
await until(`!${main}.innerText.includes('Looking')`, "position loaded");
await key("ArrowLeft");
await until(`!${main}.querySelector('.mv[aria-current=step]')`, "stepping back");
await key("ArrowRight");
await until(`${main}.querySelector('.mv[aria-current=step]')?.textContent === 'e4'`, "stepping forward");
report("arrow keys", "← steps back to the start, → forward to e4");
await key("End"); await key("Home");
await until(`!${main}.querySelector('.mv[aria-current=step]')`, "Home");
report("Home / End", "work");
await key("ArrowRight"); await key("ArrowRight");     // e4, then the most common reply
await until(`${main}.querySelectorAll('.mv').length >= 2`, "a second move");
await shot("explorer");
for (const [tab, wait] of [["Plans", ".plan"], ["Structures", "h3"], ["Games", "#g-player"]]) {
  await js(`[...${main}.querySelectorAll('[role=tab]')].find((b) => b.textContent.trim() === ${JSON.stringify(tab)}).click()`);
  await until(`${main}.querySelector(${JSON.stringify(wait)})`, tab + " tab", 60);
  await sleep(300);
  await shot("explorer-" + tab.toLowerCase());
}
await click("Search");
await until(`${main}.innerText.includes('Review →')`, "search results", 60);
report("games tab", (await js(`${main}.innerText`)).match(/[\d,]+ games\s/)?.[0]?.trim());
// phase: auto-detected, then pinned
report("phase text", (await text()).match(/(Opening|Middlegame|Endgame) · [^\n]*/)?.[0]);
await click("Endgame");
await until(`${main}.innerText.includes('pinned by you')`, "pinning a phase");
await key("a");
await until(`${main}.innerText.includes('auto-detected')`, "Auto key");
report("phase pin and Auto key", "work");

// ---- set up a position from a FEN ----
await js(`[...${main}.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Set up a position').click()`);
await until(`document.querySelector('.dlg #fen-in')`, "the set-up dialog");
const fen = "r1bqk2r/2ppbppp/p1n2n2/1p2p3/4P3/1B3N2/PPPP1PPP/RNBQR1K1 b kq - 1 7";
await js(`(() => { const i = document.querySelector('#fen-in'); i.value = ${JSON.stringify(fen)}; i.dispatchEvent(new Event('input', {bubbles: true})); })()`);
await click("Load FEN", "document.querySelector('.dlg')");
await until(`!document.querySelector('.dlg')`, "the dialog closing");
await until(`!${main}.querySelector('.mv')`, "the new position (an empty record)");
await until(`!${main}.innerText.includes('Looking')`, "its statistics");
report("set up a position", "FEN loaded; " + (await text()).match(/[\d,]+ games/)?.[0]);

// ---- settings dialog: board and piece design, sidebar ----
await js(`[...${main}.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Settings').click()`);
await until(`document.querySelector('.dlg')`, "the settings dialog");
await js(`[...document.querySelectorAll('.dlg [role=radio]')].find((b) => b.textContent.trim() === 'Walnut').click()`);
await js(`[...document.querySelectorAll('.dlg [role=radiogroup][aria-label="Piece design"] [role=radio]')].find((b) => b.textContent.trim() === 'Neo').click()`);
await sleep(400);
await shot("settings-dialog");
await key("Escape");
await until(`!document.querySelector('.dlg')`, "closing the dialog with Escape");
await until(`${main}.querySelector('svg.board image[href*="pieces/neo"]') && ${main}.querySelector('svg.board pattern image[href*="walnut"]')`, "the chosen board and pieces");
report("board and piece design", "Walnut board and Neo pieces drawn");
await shot("explorer-themed");
await js(`document.querySelector('.edge').click()`);
await until(`document.querySelector('.shell.mini')`, "the sidebar collapsing");
await shot("mini");
await key("[");
await until(`!document.querySelector('.shell.mini')`, "the sidebar expanding with [");
report("sidebar", "collapses and expands (button and [ key)");
await js(`localStorage.removeItem('chesslab.ui')`);

// ---- Vietnamese: pick it in the settings dialog, check the screens change and the design names do not ----
await js(`[...${main}.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Settings').click()`);
await until(`document.querySelector('.dlg')`, "the settings dialog");
await js(`[...document.querySelectorAll('.dlg [role=radio]')].find((b) => b.textContent.trim() === 'Tiếng Việt').click()`);
await sleep(400);
const vi = await js(`JSON.stringify({ nav: [...document.querySelectorAll('.side .navbtn')].map((b) => b.textContent.trim()), dlg: document.querySelector('.dlg h2').textContent, designs: [...document.querySelectorAll('.dlg [role=radiogroup][aria-label="Kiểu quân cờ"] [role=radio] span:last-child')].map((e) => e.textContent.trim()).slice(0, 5) })`).then(JSON.parse);
report("vietnamese", `nav ${vi.nav.join(" / ")}; dialog "${vi.dlg}"; piece designs ${vi.designs.join(", ")}`);
if (vi.nav[0] !== "Khám phá" || vi.designs.includes("Lý thuyết")) throw new Error("the Vietnamese screens are wrong");
await shot("vietnamese");
await js(`[...document.querySelectorAll('.dlg [role=radio]')].find((b) => b.textContent.trim() === 'English').click()`);
await sleep(300);
await key("Escape");
report("back to English", await js(`[...document.querySelectorAll('.side .navbtn')].map((b) => b.textContent.trim()).join(" / ")`));

// ---- My games ----
await nav("My games");
await js(`(() => { const i = document.querySelector('#user'); i.value = ${JSON.stringify(me)}; i.dispatchEvent(new Event('input', {bubbles: true})); })()`);
await t.setFile(mineFile);
await until(`${main}.innerText.includes('games loaded')`, "the games loading");
report("loaded", (await text()).match(/[\d,]+ games loaded/)?.[0]);
await until(`${main}.querySelector('.tile b')?.textContent.trim() !== '0'`, "statistics");
report("statistics tiles", (await js(`[...${main}.querySelectorAll('.tile')].map((e) => e.innerText.replace(/\\n/g, ' ')).join(' | ')`)));
await shot("mygames");
await click("Find my leaks");
await until(`${main}.innerText.includes('games checked') || ${main}.innerText.includes('No move you repeated') || ${main}.querySelector('.error')`, "the leak finder", 240);
report("leak finder", (await text()).match(/[\d,]+ games checked[^\n]*|No move you repeated[^\n]*|none of those games[^\n]*/)?.[0]);
await shot("leaks");
await js(`[...${main}.querySelectorAll('[role=tab]')].find((b) => b.textContent.trim() === 'Games').click()`);

// ---- Database: a game opened from the list is analysed, then stepped with the arrow keys ----
await js(`${main}.querySelector('.leak').click()`);
const rs = await until(`document.querySelector('main.work > section:not([hidden]) .rvt')`, "the review", 180);
report("review of one game (s)", rs);
await sleep(500);
await shot("review");
await key("End");
await until(`${main}.querySelector('.gv .mv[aria-current=step]')`, "End key");
await key("Home");
await key("ArrowRight"); await key("ArrowRight"); await key("ArrowRight");
const at = await js(`${main}.querySelector('.gv .mv[aria-current=step]')?.textContent.trim()`);
report("review arrow keys", `after three → the record is at "${at}"`);
await shot("review-stepped");

// ---- Train ----
await nav("Train");
await until("window.__train && window.__train.status !== 'loading'", "the trainer", 30);
await js(`(() => { const i = ${main}.querySelector('#how-many'); i.value = '30'; i.dispatchEvent(new Event('input', {bubbles: true})); })()`);
await until(`[...${main}.querySelectorAll('button')].some((b) => b.textContent.trim() === 'Generate puzzles' && !b.disabled)`, "the Generate button", 30);
await click("Generate puzzles");
await until(`${main}.innerText.includes('Added')`, "generation", 180);
report("generate", (await text()).match(/Added[^\n]*/)?.[0]);
await until("window.__train && window.__train.status === 'play'", "a puzzle", 30);
const puzzle = () => js("JSON.stringify({ ...window.__train.p, status: window.__train.status })").then(JSON.parse);
const centre = async (sq, black) => {
  const f = sq.charCodeAt(0) - 97, r = +sq[1] - 1;
  const b = await js(`(() => { const s = ${main}.querySelector('svg.board'); const r = s.getBoundingClientRect(); return [r.x, r.y, r.width]; })()`);
  const x = black ? 7 - f : f, y = black ? r : 7 - r;
  return [b[0] + ((x + 0.5) / 8) * b[2], b[1] + ((y + 0.5) / 8) * b[2]];
};
const drag = async (from, to, black) => {
  const a = await centre(from, black), b = await centre(to, black);
  await mouse("mousePressed", ...a); await mouse("mouseMoved", (a[0] + b[0]) / 2, (a[1] + b[1]) / 2); await mouse("mouseMoved", ...b); await mouse("mouseReleased", ...b);
  await sleep(150);
};
let p = await puzzle();
let black = p.turn === "black";
let refused = false;
for (const [f, to] of [["a2", "a3"], ["h2", "h3"], ["a7", "a6"], ["h7", "h6"], ["g1", "h1"], ["g8", "h8"]]) {
  if (f + to === p.solution[0]) continue;
  await drag(f, to, black);
  if ((await text()).includes("Not the best move")) { refused = true; break; }
}
report("train: wrong move", refused ? "refused with a message" : "none tried");
const solve = async (play) => {
  for (let k = 0; k < p.solution.length; k += 2) {
    await until(`window.__train.status !== 'lead' && window.__train.status !== 'reply' && window.__train.k === ${k}`, "my turn", 15);
    await play(p.solution[k].slice(0, 2), p.solution[k].slice(2, 4));
  }
};
await solve((from, to) => drag(from, to, black));
await until(`${main}.innerText.includes('Correct!')`, "a correct answer", 10);
report("train: mouse answer", "accepted");
await sleep(2200);
await click("Next puzzle");
await until("window.__train.status === 'play'", "the next puzzle", 15);
p = await puzzle();
black = p.turn === "black";
await js(`${main}.querySelector('svg.board').focus()`);
const cursorTo = async (sq) => {
  for (let i = 0; i < 20; i++) {
    const said = await js(`${main}.querySelector('.sr')?.textContent ?? ''`);
    const here = said.slice(0, 2);
    if (here === sq) return;
    const [hf, hr, tf, tr] = [here.charCodeAt(0) - 97, +here[1], sq.charCodeAt(0) - 97, +sq[1]];
    const s = black ? -1 : 1;
    if (tf !== hf) await key((tf > hf) === (s === 1) ? "ArrowRight" : "ArrowLeft");
    else await key((tr > hr) === (s === 1) ? "ArrowUp" : "ArrowDown");
  }
  throw new Error("cursor stuck");
};
await solve(async (from, to) => { await cursorTo(from); await key("Enter"); await cursorTo(to); await key("Enter"); });
await until(`${main}.innerText.includes('Correct!')`, "a correct keyboard answer", 10);
report("train: keyboard answer", `${p.san[0]} with arrow keys and Enter`);
await shot("train");

// ---- Settings screen ----
await nav("Settings");
await sleep(300);
report("settings screen", (await text()).match(/Indexed games: [^\n]*/)?.[0]);
await shot("settings");
report("console problems", t.problems.length ? t.problems.join(" | ") : "none");
process.exit(0);
