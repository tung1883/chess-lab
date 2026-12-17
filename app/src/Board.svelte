<script>
  import PIECES from "./pieces.js";
  import { pieces } from "./lib.js";

  let { fen, flip = false, arrows = [], nums = [], highlight = [], badge = null, legal = null, onmove = null, onsquare = null } = $props();

  let svg;
  let from = $state(null);
  let drag = $state(null);
  let promoting = $state(null);
  const board = $derived(pieces(fen));
  const targets = $derived(from === null || !legal ? [] : legal.filter((m) => m.from === from));

  // A new position clears the selection. The derived value matters: reading `fen` directly would
  // also re-run this whenever any spread prop (arrows, numbers) changes.
  const position = $derived(fen);
  $effect(() => { position; from = null; drag = null; promoting = null; });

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
  function down(e) {
    const q = square(e);
    if (q === null) return;
    if (onsquare) return onsquare(q);
    if (!legal) return;
    if (from !== null && from !== q && play(from, q)) return;
    if (legal.some((m) => m.from === q)) {
      svg.setPointerCapture(e.pointerId);
      from = q;
      drag = { q, xy: point(e), moved: false };
    } else from = null;
  }
  function move(e) {
    if (!drag) return;
    const xy = point(e);
    // a few pixels of jitter is still a click
    drag = { ...drag, xy, moved: drag.moved || square(e) !== drag.q };
  }
  function up(e) {
    if (!drag) return;
    const q = square(e), was = drag;
    drag = null;
    if (was.moved && q !== null && q !== was.q) play(was.q, q);
  }

  function arrow(path, width) {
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
    const bx = x1 - ux * 36, by = y1 - uy * 36, half = width * 1.6;
    pts[pts.length - 1] = [bx, by];
    return { line: pts.join(" "), head: `${x1},${y1} ${bx - uy * half},${by + ux * half} ${bx + uy * half},${by - ux * half}` };
  }
</script>

<div class="board-wrap">
  <svg bind:this={svg} viewBox="0 0 800 800" class="board" role="application" aria-label="Chess board"
    onpointerdown={down} onpointermove={move} onpointerup={up}>
    {#each Array(64) as _, q}
      {@const [x, y] = at(q)}
      {@const light = ((q % 8) + Math.floor(q / 8)) % 2}
      <rect x={x - 50} y={y - 50} width="100" height="100" fill={light ? "#ebecd0" : "#739552"} />
      {#if highlight.includes(q) || from === q}<rect x={x - 50} y={y - 50} width="100" height="100" fill="#f7f769" opacity=".55" />{/if}
      {#if q % 8 === (flip ? 7 : 0)}<text x={x - 44} y={y - 28} class="coord" fill={light ? "#739552" : "#ebecd0"}>{Math.floor(q / 8) + 1}</text>{/if}
      {#if Math.floor(q / 8) === (flip ? 7 : 0)}<text x={x + 32} y={y + 43} class="coord" fill={light ? "#739552" : "#ebecd0"}>{"abcdefgh"[q % 8]}</text>{/if}
    {/each}
    {#each Object.entries(board) as [q, p] (q)}
      {#if !(drag?.moved && drag.q === +q)}
        {@const [x, y] = at(+q)}
        <g transform="translate({x - 47.5},{y - 47.5}) scale(2.111)">{@html PIECES[p]}</g>
      {/if}
    {/each}
    {#each targets as t}
      {@const [x, y] = at(t.to)}
      <circle cx={x} cy={y} r="17" fill="#000" opacity=".25" />
    {/each}
    {#each arrows as a}
      {@const s = arrow(a.path, a.width ?? 16)}
      <g opacity={a.op ?? 0.85} pointer-events="none">
        <polyline points={s.line} fill="none" stroke={a.color} stroke-width={a.width ?? 16} stroke-linejoin="round" stroke-linecap="round" />
        <polygon points={s.head} fill={a.color} />
      </g>
    {/each}
    {#each nums as n}
      {@const [x, y] = at(n.sq)}
      {@const half = Math.max(20, String(n.n).length * 8)}
      <g pointer-events="none">
        <rect x={Math.min(x + 30, 798 - half) - half} y={y - 50} width={half * 2} height="40" rx="20" fill={n.color} stroke="#fff" stroke-width="3" />
        <text x={Math.min(x + 30, 798 - half)} y={y - 22} class="num">{n.n}</text>
      </g>
    {/each}
    {#if badge}
      {@const [x, y] = at(badge.sq)}
      <g pointer-events="none">
        <circle cx={x + 28} cy={y - 28} r="26" fill={badge.color} stroke="#fff" stroke-width="3" />
        <text x={x + 28} y={y - 19} class="num">{badge.text}</text>
      </g>
    {/if}
    {#if drag?.moved}
      <g transform="translate({drag.xy[0] - 47.5},{drag.xy[1] - 47.5}) scale(2.111)" pointer-events="none">{@html PIECES[board[drag.q]]}</g>
    {/if}
  </svg>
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
