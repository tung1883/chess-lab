// Arrow keys inside a group of radio buttons: move to the next one and choose it.
export function roving(e) {
  const k = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
  if (!k) return;
  e.preventDefault();
  const els = [...e.currentTarget.parentElement.querySelectorAll("[role=radio]")];
  const i = (els.indexOf(e.currentTarget) + k + els.length) % els.length;
  els[i].focus();
  els[i].click();
}
