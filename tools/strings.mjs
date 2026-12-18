// Lists the text the app shows, state by state, for translation: node tools/strings.mjs <pgn of your games> <your name>
// Prints the strings that app/src/vi.js does not translate yet (all of them with --all).
import fs from "node:fs";
import { connect, sleep } from "./cdp.mjs";
const [mineFile, me] = process.argv.slice(2).filter((a) => !a.startsWith("--"));
const t = await connect(".");
const { js, main, until, click, key, nav, send } = t;
const seen = new Set();
const VI = process.argv.includes("--vi");
async function grab() {
  if (VI) { await js("window.__setLang('vi')"); await sleep(120); }
  const list = await js(`(() => {
    const out = new Set();
    const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n; (n = w.nextNode()); ) { if (n.parentElement.closest('script,style,svg')) continue; const s = n.nodeValue.trim(); if (s) out.add(s); }
    for (const el of document.querySelectorAll('[aria-label],[title],[placeholder]')) for (const a of ['aria-label','title','placeholder']) { const v = el.getAttribute(a); if (v && v.trim()) out.add(v.trim()); }
    return [...out];
  })()`);
  list.forEach((s) => seen.add(s));
  if (VI) await js("window.__setLang('en')");
}
const tab = (name) => js(`[...${main}.querySelectorAll('[role=tab]')].find((b) => b.textContent.trim() === ${JSON.stringify(name)})?.click()`);

await js(`localStorage.removeItem("chesslab.ui")`);
await send("Page.reload");
await sleep(2500);
await nav("Explorer");
await until(`${main}.querySelector('.row')`, "explorer", 90);
await until(`${main}.querySelector('.evnum')?.textContent.trim()`, "eval", 60);
await grab();
await js(`[...${main}.querySelectorAll('.row')].find((r) => r.querySelector('b').textContent === 'e4').click()`);
await until(`!${main}.innerText.includes('Looking')`, "e4");
await key("ArrowRight"); await sleep(800);
await until(`!${main}.innerText.includes('Looking')`, "reply");
await grab();
for (const [name, wait] of [["Plans", ".plan"], ["Structures", "h3"], ["Games", "#g-player"]]) { await tab(name); await until(`${main}.querySelector(${JSON.stringify(wait)})`, name, 60); await sleep(300); await grab(); }
await click("Search"); await until(`${main}.innerText.includes('Review →')`, "search", 60); await grab();
await js(`${main}.querySelector('.rightcol .rows .leak')`); 
await click("Middlegame"); await sleep(300); await grab();
await click("Endgame"); await sleep(300); await grab();
await click("Opening"); await tab("Next moves");
// dialogs
await js(`[...${main}.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Set up a position').click()`);
await until(`document.querySelector('.dlg')`, "setup"); await grab(); await key("Escape"); await sleep(300);
await js(`[...${main}.querySelectorAll('button')].find((b) => b.getAttribute('aria-label') === 'Settings').click()`);
await until(`document.querySelector('.dlg')`, "settings"); await grab();
await js(`document.querySelector('.selbtn') && 0`); await key("Escape"); await sleep(300);
await js(`document.querySelector('.collapse').click()`); await sleep(300); await grab(); await js(`document.querySelector('.collapse').click()`);
// select open
await js(`${main}.querySelector('.selbtn').click()`); await sleep(200); await grab(); await key("Escape");
// my games
await nav("My games");
await js(`(() => { const i = document.querySelector('#user'); i.value = ${JSON.stringify(me)}; i.dispatchEvent(new Event('input', {bubbles: true})); })()`);
await grab();
await t.setFile(mineFile);
await until(`${main}.innerText.includes('games loaded')`, "games");
await sleep(500); await grab();
await tab("Openings"); await grab(); await tab("Results"); await grab(); await tab("Games"); await grab();
await click("Find my leaks");
await until(`${main}.innerText.includes('games checked') || ${main}.innerText.includes('No move you repeated')`, "leaks", 240);
await sleep(500); await grab();
// review
await nav("Review"); await sleep(400); await grab();
await nav("My games"); await tab("Games");
await js(`${main}.querySelector('.leak').click()`);
await until(`document.querySelector('main.work > section:not([hidden]) .rvt')`, "review", 240);
await sleep(500); await grab();
for (let i = 0; i < 40; i++) { await key("ArrowRight"); const txt = await js(`${main}.querySelector('.callout')?.innerText ?? ''`); if (/Blunder|Mistake|Inaccuracy|Great/.test(txt)) { await grab(); break; } }
await key("Home"); await key("ArrowRight"); await sleep(200); await grab();
// train
await nav("Train");
await until("window.__train && window.__train.status !== 'loading'", "trainer", 30);
await grab();
if (await js("window.__train.status") === "play") {
  await click("Hint"); await sleep(200); await grab();
  await click("Show answer"); await sleep(300); await grab();
}
await nav("Settings"); await sleep(300); await grab();
const all = [...seen].sort();
const known = (await import("../app/src/vi.js")).default;
const missing = process.argv.includes("--vi") ? all.filter((s) => !/[ăâđêôơưÀ-ỹ]/i.test(s)) : all.filter((s) => !(s in known));
fs.writeFileSync("strings_all.json", JSON.stringify(all, null, 1));
console.log(process.argv.includes("--all") ? all.join("\n") : missing.join("\n"));
console.error(`\n${all.length} strings, ${missing.length} without a translation`);
process.exit(0);
