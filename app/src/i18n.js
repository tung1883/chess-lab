// Translation of what the screens show. Components are written in English; when another language is on,
// every text node and label on the page is looked up in a dictionary (and in a few patterns for text
// with numbers in it) and swapped, and swapped back when English returns. Anything without an entry
// stays English, as does text that comes from the engine or the database (opening names) and anything
// inside an element marked translate="no" (the names of board and piece designs).
import VI, { VI_PATTERNS } from "./vi.js";

const LANGS = { vi: { words: VI, patterns: VI_PATTERNS } };
const ATTRS = ["aria-label", "title", "placeholder", "alt"];
const nodes = new WeakMap(); // text node -> { orig, shown }
const attrs = new WeakMap(); // element -> { name: { orig, shown } }
let lang = null;
let obs = null;

function translate(s) {
  const dict = LANGS[lang];
  if (!dict) return s;
  const core = s.trim();
  if (!core) return s;
  let out = dict.words[core];
  if (out === undefined) {
    for (const [re, f] of dict.patterns) {
      const m = core.match(re);
      if (m) {
        out = f(...m.slice(1));
        break;
      }
    }
  }
  return out === undefined ? s : s.slice(0, s.indexOf(core)) + out + s.slice(s.indexOf(core) + core.length);
}

function text(n) {
  if (n.parentElement?.closest("[translate=no]")) return;
  const cur = n.nodeValue;
  const rec = nodes.get(n);
  if (rec && cur === rec.shown) return;
  const out = translate(cur);
  nodes.set(n, { orig: cur, shown: out });
  if (out !== cur) n.nodeValue = out;
}
function attr(el, name) {
  if (el.closest("[translate=no]")) return;
  const cur = el.getAttribute(name);
  if (cur === null) return;
  const mine = attrs.get(el) ?? {};
  if (mine[name] && cur === mine[name].shown) return;
  const out = translate(cur);
  mine[name] = { orig: cur, shown: out };
  attrs.set(el, mine);
  if (out !== cur) el.setAttribute(name, out);
}
function walk(root) {
  if (root.nodeType === 3) return text(root);
  if (root.nodeType !== 1) return;
  if (root.matches?.("script,style") || root.getAttribute("translate") === "no") return;
  ATTRS.forEach((a) => attr(root, a));
  for (const c of root.childNodes) walk(c);
}
function restore(root) {
  if (root.nodeType === 3) {
    const rec = nodes.get(root);
    if (rec && root.nodeValue === rec.shown) root.nodeValue = rec.orig;
    return;
  }
  if (root.nodeType !== 1) return;
  const mine = attrs.get(root);
  if (mine) for (const [name, rec] of Object.entries(mine)) if (root.getAttribute(name) === rec.shown) root.setAttribute(name, rec.orig);
  for (const c of root.childNodes) restore(c);
}

export function setLang(next) {
  if (next === lang) return;
  obs?.disconnect();
  obs = null;
  if (lang) restore(document.body);
  lang = LANGS[next] ? next : null;
  document.documentElement.lang = lang ?? "en";
  if (!lang) return;
  walk(document.body);
  obs = new MutationObserver((list) => {
    for (const m of list) {
      if (m.type === "characterData") text(m.target);
      else if (m.type === "attributes") attr(m.target, m.attributeName);
      else m.addedNodes.forEach(walk);
    }
  });
  obs.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ATTRS });
}
