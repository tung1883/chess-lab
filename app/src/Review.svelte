<script>
  import Board from "./Board.svelte";
  import { invoke, listen, fileText } from "./lib.js";

  let { text = $bindable(""), active = true } = $props();
  let games = $state([]);
  let number = $state(0);
  let depth = $state(18);
  let data = $state(null);
  let ply = $state(0);
  let busy = $state("");
  let error = $state("");

  const CLS = {
    Book: ["≡", "#a88865"], Forced: ["→", "#8f8d89"], Great: ["!", "#5c8bb0"], Best: ["★", "#81b64c"],
    Good: ["✓", "#77915f"], Inaccuracy: ["?!", "#e0a526"], Mistake: ["?", "#e6912c"], Blunder: ["??", "#ca3431"],
  };
  const BAD = ["Inaccuracy", "Mistake", "Blunder"];

  $effect(() => {
    const t = text;
    invoke("list_pgn", { text: t }).then((g) => {
      games = g;
      number = 0;
    });
  });
  $effect(() => {
    const stop = listen("progress", ({ payload: [stage, done, total] }) => busy && stage === "Analysing" && (busy = `${stage} ${done}/${total}`));
    return () => stop.then((f) => f());
  });

  async function analyse() {
    busy = "Analysing…";
    error = "";
    data = null;
    try {
      data = await invoke("review_game", { text, number, depth });
      ply = 0;
    } catch (e) {
      error = String(e);
    }
    busy = "";
  }

  const R = $derived(data?.review);
  const position = $derived(R?.positions[ply]);
  const move = $derived(ply ? R?.plies[ply - 1] : null);
  const first = $derived(R ? R.positions[0].fen.split(" ")[1] : "w");
  const firstNo = $derived(R ? +R.positions[0].fen.split(" ")[5] : 1);
  const num = (i) => {
    const k = i + (first === "b" ? 1 : 0);
    return `${firstNo + Math.floor(k / 2)}${k % 2 ? "..." : "."}`;
  };
  const points = $derived(R ? R.positions.map((p, i) => `${(i / Math.max(1, R.positions.length - 1)) * 400},${80 - p.win * 0.8}`) : []);
  const go = (n) => (ply = Math.max(0, Math.min(R?.plies.length ?? 0, n)));
  function key(e) {
    if (!active || e.target.matches("input,textarea,select")) return;
    if (e.key === "ArrowLeft") go(ply - 1);
    if (e.key === "ArrowRight") go(ply + 1);
  }
  function graphClick(e) {
    const r = e.currentTarget.getBoundingClientRect();
    go(Math.round(((e.clientX - r.left) / r.width) * R.plies.length));
  }
</script>

<svelte:window onkeydown={key} />

<div class="panel">
  <textarea rows={data ? 2 : 10} placeholder="Paste a PGN here" bind:value={text}></textarea>
  <div class="row">
    <input type="file" accept=".pgn" onchange={async (e) => (text = await fileText(e))} />
    {#if games.length > 1}<select bind:value={number}>{#each games as g, i}<option value={i}>{g}</option>{/each}</select>{/if}
    <label>Depth <select bind:value={depth}>{#each [12, 14, 18, 22] as d}<option value={d}>{d}</option>{/each}</select></label>
    <button class="on" disabled={!!busy || !games.length} onclick={analyse}>{busy || "Analyse"}</button>
  </div>
</div>
{#if error}<div class="panel error">{error}</div>{/if}

{#if R}
  <div class="main">
    <div class="left">
      <div class="pl"><b>{data.black}</b><span class="acc">{R.black_accuracy}</span></div>
      <div class="row nowrap stretch">
        <div class="evalbar"><div style="height:{position.win}%"></div><span>{position.label}</span></div>
        <Board fen={position.fen} highlight={move ? [move.from, move.to] : []}
          arrows={move?.best ? [{ path: move.best, color: "#81b64c" }] : []}
          badge={move ? { sq: move.to, text: CLS[move.class][0], color: CLS[move.class][1] } : null} />
      </div>
      <div class="pl"><b>{data.white}</b><span class="acc">{R.white_accuracy}</span></div>
      <div class="row">
        <button onclick={() => go(0)}>⏮</button>
        <button onclick={() => go(ply - 1)}>◀</button>
        <button onclick={() => go(ply + 1)}>▶</button>
        <button onclick={() => go(R.plies.length)}>⏭</button>
      </div>
    </div>
    <div class="side">
      <div class="panel coach">
        {#if move}
          <div class="big"><i style="background:{CLS[move.class][1]}">{CLS[move.class][0]}</i> {num(ply - 1)} {move.san} · {move.class}</div>
          {#each move.notes as n}<div>{n}</div>{/each}
          {#if move.database}<div class="db">{move.database}</div>{/if}
        {:else}
          <div class="big">{data.white} – {data.black}</div>
          <div>{data.event} {data.date} · {data.result}</div>
          <div class="small">Use ← → or click a move. The green arrow is the engine's better move.</div>
        {/if}
      </div>
      <div class="panel">
        <svg viewBox="0 0 400 80" preserveAspectRatio="none" class="graph" onpointerdown={graphClick} role="img" aria-label="Evaluation graph">
          <rect width="400" height="80" fill="#4a4744" />
          <polygon points="0,80 {points.join(' ')} 400,80" fill="#e9e8e6" />
          <line x1="0" y1="40" x2="400" y2="40" stroke="#888" stroke-width=".5" />
          {#each R.plies as p, i}
            {#if BAD.includes(p.class)}<circle cx={points[i + 1].split(",")[0]} cy={points[i + 1].split(",")[1]} r="3.5" fill={CLS[p.class][1]} />{/if}
          {/each}
          <line x1={(ply / Math.max(1, R.plies.length)) * 400} y1="0" x2={(ply / Math.max(1, R.plies.length)) * 400} y2="80" stroke="#f7a21b" stroke-width="2" />
        </svg>
      </div>
      <div class="panel">
        <b>Key moments</b>
        <div class="row">
          {#each R.plies as p, i}
            {#if BAD.includes(p.class)}<button class:on={ply === i + 1} onclick={() => go(i + 1)}>{num(i)} {p.san} {CLS[p.class][0]}</button>{/if}
          {/each}
        </div>
      </div>
      <div class="panel">
        <div class="moves">
          {#each R.plies as p, i}
            <button class="mv" class:on={ply === i + 1} onclick={() => go(i + 1)}>
              <span class="small">{num(i)}</span> {p.san}
              {#if ["Great", ...BAD].includes(p.class)}<b style="color:{CLS[p.class][1]}">{CLS[p.class][0]}</b>{/if}
            </button>
          {/each}
        </div>
      </div>
      <div class="panel">
        <div class="grid">
          <span></span><b>White</b><b>Black</b>
          {#each Object.keys(CLS) as c}
            <span><i style="background:{CLS[c][1]}">{CLS[c][0]}</i> {c}</span><span>{R.white_counts[c] || 0}</span><span>{R.black_counts[c] || 0}</span>
          {/each}
        </div>
        <div class="small">Inaccuracy, mistake, blunder and accuracy follow Lichess's published rules. Book, Forced and Great are this app's own.</div>
      </div>
    </div>
  </div>
{/if}
