// Scrollbars: the native ones are hidden and a rounded thumb is drawn instead. It shows while
// scrolling or pointing at the area, then fades. Use as `use:sb` on a scrolling element.
const thumbs = new Map();
let wired = false;

function metrics(el) {
  const sh = el.scrollHeight, ch = el.clientHeight, st = el.scrollTop;
  const r = el.getBoundingClientRect();
  const track = ch - 8, th = Math.max(40, (ch / sh) * track);
  return { sh, ch, st, r, track, th, ok: sh > ch + 1 && r.height > 0 };
}
function place(el, t) {
  const m = metrics(el);
  if (!m.ok) {
    t.style.display = "none";
    return false;
  }
  t.style.display = "block";
  t.style.height = m.th + "px";
  t.style.top = m.r.top + 4 + (m.st / (m.sh - m.ch)) * (m.track - m.th) + "px";
  t.style.left = m.r.right - +(el.dataset.sbInset ?? -3) + "px";
  return true;
}
function poke(el) {
  const t = thumbs.get(el);
  if (!t || !place(el, t)) return;
  t.classList.add("on");
  clearTimeout(t._tm);
  if (!t._hold && !t._hover) t._tm = setTimeout(() => t.classList.remove("on"), 900);
}
function wire() {
  if (wired) return;
  wired = true;
  document.addEventListener("scroll", (e) => thumbs.has(e.target) && poke(e.target), true);
  document.addEventListener("pointermove", (e) => {
    const el = e.target.closest?.("[data-sb]");
    if (el && thumbs.has(el)) poke(el);
  }, true);
  addEventListener("resize", () => thumbs.forEach((t, el) => t.classList.contains("on") && place(el, t)));
}

export function sb(el, opts = {}) {
  wire();
  el.dataset.sb = "1";
  if (opts.inset !== undefined) el.dataset.sbInset = opts.inset; // pixels inside the right edge; default sits just outside it
  const t = document.createElement("div");
  t.className = "sbt";
  t.setAttribute("aria-hidden", "true");
  document.body.appendChild(t);
  thumbs.set(el, t);
  t.addEventListener("pointerenter", () => { t._hover = true; clearTimeout(t._tm); });
  t.addEventListener("pointerleave", () => { t._hover = false; poke(el); });
  t.addEventListener("pointerdown", (e) => {
    e.preventDefault();
    t.setPointerCapture(e.pointerId);
    t._hold = true;
    t.classList.add("drag");
    const y0 = e.clientY, m = metrics(el), s0 = m.st;
    const move = (ev) => { el.scrollTop = s0 + (ev.clientY - y0) * ((m.sh - m.ch) / (m.track - m.th)); };
    const up = () => { t._hold = false; t.classList.remove("drag"); t.removeEventListener("pointermove", move); t.removeEventListener("pointerup", up); poke(el); };
    t.addEventListener("pointermove", move);
    t.addEventListener("pointerup", up);
  });
  return { destroy() { t.remove(); thumbs.delete(el); } };
}
