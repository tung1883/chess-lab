<script>
  import Board from "./Board.svelte";
  import EvalBar from "./ui/EvalBar.svelte";
  import Select from "./ui/Select.svelte";
  import FilePick from "./ui/FilePick.svelte";
  import { invoke, listen } from "./lib.js";
  import { nav, ui } from "./store.svelte.js";
  import { sb } from "./sb.js";
  import { TOOLS } from "./icons.js";

  let { active = true } = $props();
  let text = $state("");
  let games = $state([]);
  let number = $state(0);
  let data = $state(null);
  let ply = $state(0);
  let flip = $state(false);
  let busy = $state("");
  let error = $state("");

  const CLS = {
    Book: ["≡", "#a88865", "#fff"], Forced: ["→", "#8f8d89", "#fff"], Great: ["!", "#5c8bb0", "#fff"], Best: ["★", "#81b64c", "#10200a"],
    Good: ["✓", "#77915f", "#fff"], Inaccuracy: ["?!", "#e0a526", "#2a1d00"], Mistake: ["?", "#e6912c", "#2a1500"], Blunder: ["??", "#ca3431", "#fff"],
  };
  const BAD = ["Inaccuracy", "Mistake", "Blunder"];
  const SHOWN = ["Great", ...BAD];

  // a game handed over by another screen is analysed straight away
  let seenN = 0;
  $effect(() => {
    const n = nav.review;
    if (n && n.n !== seenN) {
      seenN = n.n;
      text = n.text;
      data = null;
      loadList().then(() => games.length === 1 && analyse());
    }
  });
  async function loadList() {
    games = await invoke("list_pgn", { text });
    number = 0;
  }
  $effect(() => {
    const stop = listen("progress", ({ payload: [stage, done, total] }) => busy && stage === "Analysing" && (busy = `${stage} ${done}/${total}`));
    return () => stop.then((f) => f());
  });

  async function analyse() {
    busy = "Analysing…";
    error = "";
    data = null;
    try {
      data = await invoke("review_game", { text, number, depth: ui.depth });
      ply = 0;
      flip = false;
    } catch (e) {
      error = String(e);
    }
    busy = "";
  }

  const R = $derived(data?.review);
  const position = $derived(R?.positions[ply]);
  const move = $derived(ply ? R?.plies[ply - 1] : null);
  const firstBlack = $derived(R ? R.positions[0].fen.split(" ")[1] === "b" : false);
  const firstNo = $derived(R ? +R.positions[0].fen.split(" ")[5] || 1 : 1);
  const num = (i) => {
    const k = i + (firstBlack ? 1 : 0);
    return `${firstNo + Math.floor(k / 2)}${k % 2 ? "..." : "."}`;
  };
  const rows = $derived.by(() => {
    if (!R) return [];
    const out = [];
    let i = 0, no = firstNo;
    if (firstBlack && R.plies.length) { out.push({ no, w: null, b: 0 }); i = 1; no++; }
    for (; i < R.plies.length; i += 2, no++) out.push({ no, w: i, b: i + 1 < R.plies.length ? i + 1 : null });
    return out;
  });
  $effect(() => {
    ply;
    queueMicrotask(() => document.querySelector(".rv-view .mv[aria-current=step]")?.scrollIntoView({ block: "nearest" }));
  });

  const go = (n) => (ply = Math.max(0, Math.min(R?.plies.length ?? 0, n)));
  function key(e) {
    if (!active || !R || nav.settings || e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.target.closest?.("input,textarea")) return;
    const inWidget = e.target.closest?.("[role=radiogroup],[role=tablist],[role=listbox],[role=option]");
    if (inWidget && (e.key.startsWith("Arrow") || e.key === "Home" || e.key === "End")) return;
    if (e.key === "ArrowLeft") { e.preventDefault(); go(ply - 1); }
    else if (e.key === "ArrowRight") { e.preventDefault(); go(ply + 1); }
    else if (e.key === "Home") { e.preventDefault(); go(0); }
    else if (e.key === "End") { e.preventDefault(); go(R.plies.length); }
    else if (e.key === "f" || e.key === "F") flip = !flip;
  }

  const gx = (i) => (i / Math.max(1, R.positions.length - 1)) * 340;
  const gy = (win) => 76 - win * 0.76;
  const points = $derived(R ? R.positions.map((p, i) => `${gx(i).toFixed(1)},${gy(p.win).toFixed(1)}`) : []);
  function graphClick(e) {
    const r = e.currentTarget.getBoundingClientRect();
    go(Math.round(((e.clientX - r.left) / r.width) * R.plies.length));
  }
  const evalWords = (label) => label;
</script>

<svelte:window onkeydown={key} />

<div class="head">
  <h1>Game review<small>{data ? `${data.white} – ${data.black} · ${data.result} · ${data.event} ${data.date}` : "Analyse a game with the engine, move by move"}</small></h1>
  <div class="hx">
    {#if data}<button class="btn" onclick={() => (data = null)}>Analyse another</button>{/if}
    <button class="btn" onclick={() => (nav.tab = "games")}>← My games</button>
  </div>
</div>

{#if error}<div class="panel error" style="margin-bottom:10px">{error}</div>{/if}

{#if !R}
  <div class="pad" use:sb>
    <div class="stack" style="max-width:760px">
      <section class="panel stack">
        <h2 style="margin:0">Choose a game</h2>
        <FilePick onload={(t) => { text = t; loadList(); }} />
        <div class="field"><label for="pgn-text">or paste a PGN</label><textarea id="pgn-text" class="inp" rows="8" placeholder="[Event …]&#10;1. e4 e5 …" bind:value={text} oninput={loadList}></textarea></div>
        {#if games.length > 1}<Select label="Game" bind:value={number} options={games.map((g, i) => ({ value: i, text: g }))} />{/if}
        <div class="hx">
          <button class="btn pri" disabled={!!busy || !games.length} onclick={analyse}>{busy || "Analyse"}</button>
          <span class="small">Engine depth {ui.depth} (change it in Settings). You can also pick a game in My games.</span>
        </div>
      </section>
    </div>
  </div>
{:else}
  <div class="ex rv-view" style="--bh: max(300px, min(calc(100vh - 205px), calc(100vw - var(--side) - 560px)))">
    <div class="boardcol">
      <div class="pl" style="width:calc(var(--bh) + 26px)"><b>{flip ? data.white : data.black}</b><span class="acc">{flip ? R.white_accuracy : R.black_accuracy}</span></div>
      <div class="boardrow">
        {#if ui.evalbar}<EvalBar white={position.win} label={position.label} {flip} words="" />{/if}
        <div class="bw">
          <Board fen={position.fen} {flip} highlight={move ? [move.from, move.to] : []}
            arrows={move?.best ? [{ path: move.best, color: "#81b64c" }] : []}
            badge={move && SHOWN.includes(move.class) ? { sq: move.to, text: CLS[move.class][0], color: CLS[move.class][1] } : null} />
        </div>
        <div class="boardtools" role="group" aria-label="Board tools">
          <button class="icobtn xs" aria-label="Settings" title="Settings" onclick={() => (nav.settings = true)}>{@html TOOLS.gear}</button>
          <button class="icobtn xs" aria-label="Flip board" title="Flip board (F)" onclick={() => (flip = !flip)}>{@html TOOLS.flip}</button>
        </div>
      </div>
      <div class="pl" style="width:calc(var(--bh) + 26px)"><b>{flip ? data.black : data.white}</b><span class="acc">{flip ? R.black_accuracy : R.white_accuracy}</span></div>
    </div>

    <div class="rightcol"><div class="rc rv">
      <section class="panel" aria-label="Game summary">
        <table class="rvt">
          <thead><tr><th><span class="sr">Measure</span></th><th scope="col">{data.white}</th><th scope="col">{data.black}</th></tr></thead>
          <tbody>
            <tr><th scope="row">Accuracy</th><td><b>{R.white_accuracy}</b></td><td><b>{R.black_accuracy}</b></td></tr>
            {#each ["Great", ...BAD] as c}
              <tr><th scope="row"><span class="dot" style="background:{CLS[c][1]}"></span>{c === "Inaccuracy" ? "Inaccuracies" : c + "s"}</th><td>{R.white_counts[c] || 0}</td><td>{R.black_counts[c] || 0}</td></tr>
            {/each}
          </tbody>
        </table>
      </section>
      <section class="panel rvg" aria-label="Evaluation graph">
        <div role="img" aria-label="Evaluation graph over the game. Click to jump to a move." style="height:100%">
          <svg viewBox="0 0 340 76" preserveAspectRatio="none" onpointerdown={graphClick} aria-hidden="true">
            <rect width="340" height="76" fill="#4b4b4b" />
            <polygon points="0,76 {points.join(' ')} 340,76" fill="#fff" />
            <line x1="0" x2="340" y1="38" y2="38" stroke="#888" stroke-width="1" stroke-dasharray="3 3" vector-effect="non-scaling-stroke" />
            {#each R.plies as p, i}
              {#if BAD.includes(p.class)}<circle cx={gx(i + 1)} cy={gy(R.positions[i + 1].win)} r="3.5" fill={CLS[p.class][1]} vector-effect="non-scaling-stroke" />{/if}
            {/each}
            <line x1={gx(ply)} x2={gx(ply)} y1="0" y2="76" stroke="#1cb0f6" stroke-width="3" vector-effect="non-scaling-stroke" />
          </svg>
        </div>
      </section>
      <section class="panel rec grow" aria-label="Game record">
        <div class="rhead"><h2>Moves</h2>
          <div class="stepctl" role="group" aria-label="Move controls">
            <button class="icobtn sm" aria-label="First position" onclick={() => go(0)}>⏮</button>
            <button class="icobtn sm" aria-label="Previous move" onclick={() => go(ply - 1)}>◀</button>
            <button class="icobtn sm" aria-label="Next move" onclick={() => go(ply + 1)}>▶</button>
            <button class="icobtn sm" aria-label="Last position" onclick={() => go(R.plies.length)}>⏭</button>
          </div>
        </div>
        <div class="mlist" role="group" aria-label="Moves" use:sb>
          <div class="mrow start"><span class="n"></span><button class="mv" aria-current={ply === 0 ? "step" : undefined} onclick={() => go(0)}>Start</button></div>
          {#each rows as r}
            {#snippet cell(i)}
              <button class="mv" aria-current={ply === i + 1 ? "step" : undefined} onclick={() => go(i + 1)}>{R.plies[i].san}{#if SHOWN.includes(R.plies[i].class)} <span class="gl" style="--c:{CLS[R.plies[i].class][1]};--t:{CLS[R.plies[i].class][2]}" aria-hidden="true">{CLS[R.plies[i].class][0]}</span><span class="sr">{R.plies[i].class}</span>{/if}</button>
            {/snippet}
            <div class="mrow">
              <span class="n">{r.no}.</span>
              {#if r.w !== null}{@render cell(r.w)}{:else}<span></span>{/if}
              {#if r.b !== null}{@render cell(r.b)}{/if}
            </div>
          {/each}
        </div>
      </section>
      <section class="panel callout" aria-live="polite">
        {#if move}
          <span class="gl" style="--c:{CLS[move.class][1]};--t:{CLS[move.class][2]}" aria-hidden="true">{CLS[move.class][0]}</span>
          <b>{num(ply - 1)} {move.san}</b> · {move.class}
          {#each move.notes as n}<div>{n}</div>{/each}
          {#if move.database}<div class="note">{move.database}</div>{/if}
        {:else}
          <b>Start position.</b> <span class="mute">Use ← → or click a move or the graph. The green arrow is the engine's better move.</span>
        {/if}
      </section>
    </div></div>
  </div>
{/if}
