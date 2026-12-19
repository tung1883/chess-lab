<script>
  import PIECES from "./pieces.js";
  import Seg from "./ui/Seg.svelte";
  import { invoke } from "./lib.js";
  import { FLAGS } from "./icons.js";
  import { ui, nav } from "./store.svelte.js";
  import { games, getGames } from "./jobs.svelte.js";

  let { status, onchange, onclose } = $props();

  let step = $state(0);
  let picked = $state(null);
  // someone who has games keeps them unless they ask otherwise
  const choice = $derived(picked ?? (status?.games ? "later" : "free"));
  let engine = $state("");
  const LAST = 6;

  const Q = "d2d4 d7d5 c2c4 e7e6 b1c3 g8f6 c4d5 e6d5";
  const O = "#e8890c", B = "#2f7fd1";
  const xy = (s) => ["abcdefgh".indexOf(s[0]) * 100, (8 - s[1]) * 100];

  /** A small still board: the moves played, arrows for plans, marked squares. */
  function board(moves, arrows = [], marked = []) {
    const pos = {};
    ["RNBQKBNR", "PPPPPPPP"].forEach((r, y) => [...r].forEach((p, x) => (pos["abcdefgh"[x] + (y + 1)] = p)));
    ["rnbqkbnr", "pppppppp"].forEach((r, y) => [...r].forEach((p, x) => (pos["abcdefgh"[x] + (8 - y)] = p)));
    for (const m of moves.split(" ")) {
      pos[m.slice(2)] = pos[m.slice(0, 2)];
      delete pos[m.slice(0, 2)];
    }
    let out = "";
    for (let r = 0; r < 8; r++) for (let f = 0; f < 8; f++) out += `<rect x="${f * 100}" y="${r * 100}" width="100" height="100" fill="${(r + f) % 2 ? "#739552" : "#ebecd0"}"/>`;
    for (const s of marked) {
      const [x, y] = xy(s);
      out += `<rect x="${x + 5}" y="${y + 5}" width="90" height="90" rx="12" fill="${O}" opacity=".55"/>`;
    }
    for (const s in pos) {
      const [x, y] = xy(s);
      out += `<g transform="translate(${x + 5},${y + 5}) scale(2)">${PIECES[pos[s]]}</g>`;
    }
    for (const [a, b, c = O] of arrows) {
      const [x0, y0] = xy(a).map((v) => v + 50), [x1, y1] = xy(b).map((v) => v + 50);
      const n = Math.hypot(x1 - x0, y1 - y0), u = (x1 - x0) / n, v = (y1 - y0) / n, bx = x1 - u * 38, by = y1 - v * 38;
      out += `<g opacity=".9"><line x1="${x0 + u * 20}" y1="${y0 + v * 20}" x2="${bx}" y2="${by}" stroke="${c}" stroke-width="18" stroke-linecap="round"/><polygon points="${x1},${y1} ${bx - v * 26},${by + u * 26} ${bx + v * 26},${by - u * 26}" fill="${c}"/></g>`;
    }
    return out;
  }

  // the four things to learn, in the order they matter
  const TOUR = [
    { title: "1. Plans", text: "Play your moves in the Explorer, then open Plans to see what both sides usually do next, and how it scored.", art: board(Q, [["c1", "g5"], ["e2", "e3"], ["f1", "d3"], ["c7", "c6", B]]) },
    { title: "2. Pawn structures", text: "Structures shows where your opening usually leads, and how each side plays it.", art: board(Q, [["b2", "b4"], ["b4", "b5"], ["f6", "e4", B]], ["d4", "d5", "c7", "e2"]) },
    { title: "3. Opening explorer", text: "Next moves compares how each reply scores. My games finds the moves you keep getting wrong.", art: board("d2d4 d7d5 c2c4", [["c7", "c6", B], ["e7", "e6", B], ["d5", "c4", B]]) },
    { title: "4. Your database", text: "Database searches the games. Train gives you puzzles. You can reopen this introduction from Settings.", art: board("e2e4 c7c5 g1f3 d7d6 d2d4 c5d4 f3d4 g8f6") },
  ];
  const CHOICES = [
    ["free", "Download free games (recommended)", "About 275,000 over-the-board tournament games. 800 MB, ten minutes or so."],
    ["own", "Use my own database", "A ChessBase file (.cbh) or a PGN file."],
    ["later", "Later", "Puzzles and your own games work without one. Plans and the explorer do not."],
  ];

  async function download() {
    engine = "Downloading…";
    try {
      engine = await invoke("download_engine");
    } catch (e) {
      engine = String(e);
    }
    onchange();
  }
  function next() {
    if (step === 1 && choice === "free") getGames();
    if (step === 1 && choice === "own") {
      nav.tab = "settings";
      return onclose();
    }
    if (step === LAST) return onclose();
    step++;
  }
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div class="veil">
  <div class="card" role="dialog" aria-modal="true" aria-label="Introduction">
    <div class="body">
      {#if step === 0}
        <div class="two">
          <svg viewBox="0 0 800 800" aria-hidden="true">{@html board(Q)}</svg>
          <div>
            <h1>Learn the plan, not just the move</h1>
            <p class="mute">Chess Lab shows what strong players did next from your position, and helps you train it. This takes about a minute.</p>
            <div class="lang"><Seg items={[{ value: "en", text: "English", icon: FLAGS.en }, { value: "vi", text: "Tiếng Việt", icon: FLAGS.vi }]} bind:value={ui.lang} label="Language" /></div>
          </div>
        </div>
      {:else if step === 1}
        <h1>First, give it some games</h1>
        <p class="mute">Everything is worked out from them. You can change this later in Settings.</p>
        {#if status?.games}<p class="mute"><b>You already have games, so choose Later to keep them.</b></p>{/if}
        {#each CHOICES as [value, title, text]}
          <button class="choice" aria-pressed={choice === value} onclick={() => (picked = value)}><b>{title}</b><span>{text}</span></button>
        {/each}
      {:else if step === 2}
        <h1>Getting ready</h1>
        <p class="mute">You can carry on while this runs.</p>
        {#if games.busy || games.message}
          <div class="bar"><i style="width:{100 * games.part}%"></i></div>
          <p class="mute">{games.busy ? games.stage : games.message}</p>
        {/if}
        <div class="row">
          <span>Stockfish, for evaluations and puzzles</span>
          {#if status?.engine}<b>Ready</b>{:else}<button class="btn sm" disabled={engine === "Downloading…"} onclick={download}>{engine === "Downloading…" ? engine : "Download"}</button>{/if}
        </div>
        {#if engine && engine !== "Downloading…"}<p class="mute">{engine}</p>{/if}
      {:else}
        {@const t = TOUR[step - 3]}
        <div class="two">
          <svg viewBox="0 0 800 800" aria-hidden="true">{@html t.art}</svg>
          <div><h1>{t.title}</h1><p class="mute">{t.text}</p></div>
        </div>
      {/if}
    </div>
    <div class="foot">
      <div class="dots" aria-hidden="true">{#each Array(LAST + 1) as _, i}<i class:on={i === step}></i>{/each}</div>
      <button class="btn sm" onclick={onclose}>Skip</button>
      {#if step > 0}<button class="btn sm" onclick={() => step--}>Back</button>{/if}
      <button class="btn pri sm" onclick={next}>{step === LAST ? "Start" : "Next"}</button>
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 50; background: #0007; display: grid; place-items: center; }
  .card { background: var(--bg); border-radius: 24px; width: min(860px, calc(100vw - 32px)); height: min(560px, calc(100vh - 64px)); display: flex; flex-direction: column; padding: 28px 32px; box-shadow: 0 30px 80px #0006; }
  .body { flex: 1; min-height: 0; overflow: auto; }
  h1 { font-size: 28px; line-height: 1.2; margin-bottom: 10px; }
  .mute { color: var(--mute); margin-bottom: 6px; }
  .two { display: grid; grid-template-columns: minmax(200px, 360px) 1fr; gap: 28px; align-items: center; height: 100%; }
  .two svg { width: 100%; border-radius: 10px; }
  .lang { margin-top: 18px; }
  .choice { display: block; width: 100%; text-align: left; border: 2px solid var(--line); border-bottom-width: 4px; border-radius: 18px; background: none; padding: 12px 18px; margin-top: 12px; }
  .choice[aria-pressed="true"] { background: var(--blue-bg); border-color: var(--blue-edge); }
  .choice b, .choice span { display: block; }
  .bar { height: 12px; border-radius: 6px; background: var(--line); margin: 14px 0 6px; overflow: hidden; }
  .bar i { display: block; height: 100%; background: var(--green); }
  .row { display: flex; align-items: center; justify-content: space-between; gap: 12px; border: 2px solid var(--line); border-radius: 14px; padding: 10px 14px; margin-top: 12px; }
  .foot { display: flex; align-items: center; gap: 10px; padding-top: 12px; }
  .dots { flex: 1; display: flex; gap: 7px; }
  .dots i { width: 10px; height: 10px; border-radius: 5px; background: var(--line); }
  .dots i.on { width: 26px; background: var(--green); }
</style>
