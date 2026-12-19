<script>
  import PIECES from "./pieces.js";
  import { pieces } from "./lib.js";
  import { ui } from "./store.svelte.js";
  import { boardUrl, pieceUrl } from "./themes.js";

  let { fen, flip = false, arrows = [], nums = [], highlight = [], badge = null, legal = null, onmove = null, onsquare = null, keyboard = false, marks: squares = [], onmark = null } = $props();

  let svg;
  const uid = "tex" + Math.random().toString(36).slice(2, 8);
  const tex = $derived(ui.theme !== "default");
  let from = $state(null);
  let drag = $state(null);
  let promoting = $state(null);
  let cursor = $state(null);
  let focused = $state(false);
  // the user's own arrows: drag with the right button; drawing one again removes it
  let marks = $state([]);
  let pen = $state(null);
  const WIDTH = 15, MARK = "#8e44ad";
  const board = $derived(pieces(fen));
  const targets = $derived(from === null || !legal ? [] : legal.filter((m) => m.from === from));

  // A new position clears the selection. The derived value matters: reading `fen` directly would
  // also re-run this whenever any spread prop (arrows, numbers) changes.
  const position = $derived(fen);
  $effect(() => { position; from = null; drag = null; promoting = null; marks = []; pen = null; });

  const at = (q) => {
    const x = (q % 8) * 100 + 50, y = (7 - Math.floor(q / 8)) * 100 + 50;
    return flip ? [800 - x, 800 - y] : [x, y];
  };
  function point(e) {
    const r = svg.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * 800, ((e.clientY - r.top) / r.height) * 800];
  }
  function square(e) {
    let [x, y] = point(e);
    if (x < 0 || y < 0 || x >= 800 || y >= 800) return null;
    if (flip) [x, y] = [800 - x, 800 - y];
    return Math.min(7, Math.floor(x / 100)) + (7 - Math.min(7, Math.floor(y / 100))) * 8;
  }
  function play(a, b) {
    const found = legal.filter((m) => m.from === a && m.to === b);
    if (!found.length) return false;
    from = null;
    if (found.length > 1) promoting = found;
    else onmove(found[0]);
    return true;
  }
  /** A press on a square, by pointer or keyboard. True when it picked a piece up. */
  function press(q) {
    if (onsquare) {
      onsquare(q);
      return false;
    }
    if (!legal) return false;
    if (from !== null && from !== q && play(from, q)) return false;
    if (legal.some((m) => m.from === q)) {
      from = q;
      return true;
    }
    from = null;
    return false;
  }
  function down(e) {
    const q = square(e);
    if (q === null) return;
    if (e.button === 2) {
      if (onsquare) return; // the setup board has no arrows
      svg.setPointerCapture(e.pointerId);
      pen = { from: q, to: q };
      return;
    }
    if (e.button !== 0) return;
    marks = [];
    cursor = q;
    if (press(q)) {
      svg.setPointerCapture(e.pointerId);
      drag = { q, xy: point(e), moved: false };
    }
  }
  const NAMES = { p: "pawn", n: "knight", b: "bishop", r: "rook", q: "queen", k: "king" };
  /** What a screen reader says for the cursor square. */
  const say = $derived.by(() => {
    if (!keyboard || cursor === null) return "";
    const p = board[cursor];
    const name = "abcdefgh"[cursor % 8] + (Math.floor(cursor / 8) + 1);
    return `${name}, ${p ? (p === p.toUpperCase() ? "white " : "black ") + NAMES[p.toLowerCase()] : "empty"}${from === cursor ? ", picked up" : ""}${targets.some((t) => t.to === cursor) ? ", legal move" : ""}`;
  });
  function key(e) {
    if (!keyboard) return;
    const dx = { ArrowRight: 1, ArrowLeft: -1 }[e.key] ?? 0, dy = { ArrowUp: 1, ArrowDown: -1 }[e.key] ?? 0;
    const at0 = cursor ?? legal?.[0]?.from ?? 0;
    if (dx || dy) {
      e.preventDefault();
      const s = flip ? -1 : 1; // the screen's right is the a-file when the board is flipped
      cursor = Math.max(0, Math.min(7, (at0 % 8) + dx * s)) + 8 * Math.max(0, Math.min(7, Math.floor(at0 / 8) + dy * s));
    } else if (e.key === "Enter" || e.key === " ") {
      e.preventDefault();
      cursor = at0;
      press(at0);
    } else if (e.key === "Escape") from = null;
  }
  function move(e) {
    if (pen) {
      pen = { ...pen, to: square(e) ?? pen.from };
      return;
    }
    if (!drag) return;
    const xy = point(e);
    // a few pixels of jitter is still a click
    drag = { ...drag, xy, moved: drag.moved || square(e) !== drag.q };
  }
  function up(e) {
    if (pen && e.button === 2) {
      const { from: a } = pen, b = square(e);
      pen = null;
      if (b === null || a === b) return;
      if (onmark) return onmark(a, b); // the screen keeps the arrows itself
      const rest = marks.filter(([x, y]) => x !== a || y !== b);
      marks = rest.length < marks.length ? rest : [...marks, [a, b]];
      return;
    }
    if (!drag) return;
    const q = square(e), was = drag;
    drag = null;
    if (was.moved && q !== null && q !== was.q) play(was.q, q);
  }

  function arrow(path) {
    const pts = [at(path[0])];
    for (let i = 1; i < path.length; i++) {
      const a = path[i - 1], b = path[i], A = at(a), Z = at(b);
      const df = Math.abs((a % 8) - (b % 8)), dr = Math.abs(Math.floor(a / 8) - Math.floor(b / 8));
      if ((df === 1 && dr === 2) || (df === 2 && dr === 1)) pts.push(dr === 2 ? [A[0], Z[1]] : [Z[0], A[1]]);
      pts.push(Z);
    }
    const [x0, y0] = pts.at(-2), [x1, y1] = pts.at(-1), n = Math.hypot(x1 - x0, y1 - y0);
    const ux = (x1 - x0) / n, uy = (y1 - y0) / n;
    const [sx, sy] = pts[0], [qx, qy] = pts[1], m = Math.hypot(qx - sx, qy - sy);
    pts[0] = [sx + ((qx - sx) / m) * 28, sy + ((qy - sy) / m) * 28];
    const bx = x1 - ux * 36, by = y1 - uy * 36, half = WIDTH * 1.6;
    pts[pts.length - 1] = [bx, by];
    return { line: pts.join(" "), head: `${x1},${y1} ${bx - uy * half},${by + ux * half} ${bx + uy * half},${by - ux * half}` };
  }
</script>

{#snippet piece(p, x, y)}
  {#if ui.pieces === "default"}
    <g transform="translate({x - 47.5},{y - 47.5}) scale(2.111)">{@html PIECES[p]}</g>
  {:else}
    <image href={pieceUrl(ui.pieces, p === p.toUpperCase() ? "w" : "b", p.toLowerCase())} x={x - 47.5} y={y - 47.5} width="95" height="95" />
  {/if}
{/snippet}

<div class="board-wrap">
  <svg bind:this={svg} viewBox="0 0 800 800" class="board" role="application"
    aria-label={keyboard ? "Chess board. Arrow keys move the cursor, Enter picks up or drops a piece." : "Chess board"}
    tabindex={keyboard ? 0 : undefined} onkeydown={key} onfocus={() => { focused = true; cursor ??= legal?.[0]?.from ?? 0; }} onblur={() => (focused = false)}
    onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={() => (pen = drag = null)} oncontextmenu={(e) => e.preventDefault()}>
    {#if tex}
      <defs><pattern id={uid} width="200" height="200" patternUnits="userSpaceOnUse"><image href={boardUrl(ui.theme)} width="200" height="200" /></pattern></defs>
      <rect width="800" height="800" fill="url(#{uid})" />
    {/if}
    {#each Array(64) as _, q}
      {@const [x, y] = at(q)}
      {@const light = ((q % 8) + Math.floor(q / 8)) % 2}
      {#if !tex}<rect x={x - 50} y={y - 50} width="100" height="100" fill={light ? "#ebecd0" : "#739552"} />{/if}
      {#if highlight.includes(q) || from === q}<rect x={x - 50} y={y - 50} width="100" height="100" fill="#f7f769" opacity=".55" />{/if}
      {#if q % 8 === (flip ? 7 : 0)}<text x={x - 44} y={y - 28} class="coord" fill={tex ? "#fff" : light ? "#739552" : "#ebecd0"} style={tex ? "paint-order:stroke;stroke:#0009;stroke-width:3px" : ""}>{Math.floor(q / 8) + 1}</text>{/if}
      {#if Math.floor(q / 8) === (flip ? 7 : 0)}<text x={x + 32} y={y + 43} class="coord" fill={tex ? "#fff" : light ? "#739552" : "#ebecd0"} style={tex ? "paint-order:stroke;stroke:#0009;stroke-width:3px" : ""}>{"abcdefgh"[q % 8]}</text>{/if}
    {/each}
    {#each squares as m}
      {@const [x, y] = at(m.sq)}
      <rect x={x - 50} y={y - 50} width="100" height="100" fill={m.color} opacity=".5" />
    {/each}
    {#each Object.entries(board) as [q, p] (q)}
      {#if !(drag?.moved && drag.q === +q)}
        {@const [x, y] = at(+q)}
        {@render piece(p, x, y)}
      {/if}
    {/each}
    {#if keyboard && focused && cursor !== null}
      {@const [cx, cy] = at(cursor)}
      <rect x={cx - 46} y={cy - 46} width="92" height="92" fill="none" stroke="#4aa3ff" stroke-width="8" pointer-events="none" />
    {/if}
    {#each targets as t}
      {@const [x, y] = at(t.to)}
      <circle cx={x} cy={y} r="17" fill="#000" opacity=".25" />
    {/each}
    {#each [...arrows, ...marks.map((path) => ({ path, color: MARK })), ...(pen && pen.to !== pen.from ? [{ path: [pen.from, pen.to], color: MARK }] : [])] as a}
      {@const s = arrow(a.path)}
      <g opacity="0.85" pointer-events="none">
        <polyline points={s.line} fill="none" stroke={a.color} stroke-width={WIDTH} stroke-linejoin="round" stroke-linecap="round" />
        <polygon points={s.head} fill={a.color} />
      </g>
    {/each}
    {#each nums as n}
      {@const [x, y] = at(n.sq)}
      {@const half = Math.max(20, String(n.n).length * 8)}
      <g pointer-events="none">
        <rect x={Math.min(x + 30, 798 - half) - half} y={y - 50} width={half * 2} height="40" rx="20" fill={n.color} stroke="#fff" stroke-width="3" />
        <text x={Math.min(x + 30, 798 - half)} y={y - 22} class="badge">{n.n}</text>
      </g>
    {/each}
    {#if badge}
      {@const [x, y] = at(badge.sq)}
      <g pointer-events="none">
        <circle cx={x + 28} cy={y - 28} r="26" fill={badge.color} stroke="#fff" stroke-width="3" />
        <text x={x + 28} y={y - 19} class="badge">{badge.text}</text>
      </g>
    {/if}
    {#if drag?.moved}
      <g pointer-events="none">{@render piece(board[drag.q], drag.xy[0], drag.xy[1])}</g>
    {/if}
  </svg>
  {#if keyboard}<div class="sr" aria-live="polite">{say}</div>{/if}
  {#if promoting}
    <div class="promote">
      {#each promoting as m}
        <button onclick={() => { promoting = null; onmove(m); }} aria-label="Promote to {m.promotion}">
          <svg viewBox="0 0 45 45" width="64" height="64">{@html PIECES[fen.split(" ")[1] === "w" ? m.promotion.toUpperCase() : m.promotion]}</svg>
        </button>
      {/each}
      <button onclick={() => (promoting = null)}>Cancel</button>
    </div>
  {/if}
</div>
