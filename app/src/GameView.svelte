<script>
  import Board from "./Board.svelte";
  import EvalBar from "./ui/EvalBar.svelte";
  import Switch from "./ui/Switch.svelte";
  import { invoke, listen, START } from "./lib.js";
  import { nav, ui, openExplorer } from "./store.svelte.js";
  import { sb } from "./sb.js";
  import { TOOLS } from "./icons.js";
  import Lichess from "./Lichess.svelte";

  // source: { id, ply } from the database, or { text, number, analyse } from a PGN
  let { source, active = true, onback } = $props();

  let game = $state(null);
  let analysis = $state(null);
  let ply = $state(0);
  let flip = $state(false);
  let notes = $state(true);
  let busy = $state("");
  let error = $state("");

  const CLS = {
    Book: ["≡", "#a88865", "#fff"], Forced: ["→", "#8f8d89", "#fff"], Great: ["!", "#5c8bb0", "#fff"], Best: ["★", "#81b64c", "#10200a"],
    Good: ["✓", "#77915f", "#fff"], Inaccuracy: ["?!", "#e0a526", "#2a1d00"], Mistake: ["?", "#e6912c", "#2a1500"], Blunder: ["??", "#ca3431", "#fff"],
  };
  const BAD = ["Inaccuracy", "Mistake", "Blunder"];
  const SHOWN = ["Great", ...BAD];
  const NAG = { 1: "!", 2: "?", 3: "!!", 4: "??", 5: "!?", 6: "?!", 7: "□", 10: "=", 13: "∞", 14: "⩲", 15: "⩱", 16: "±", 17: "∓", 18: "+−", 19: "−+" };
  // ChessBase's drawing colours
  const INK = { 2: "#2f7fd1", 3: "#e8890c", 4: "#d63030" };

  $effect(() => {
    const s = source;
    game = null;
    analysis = null;
    error = "";
    ply = 0;
    flip = false;
    (s.id != null ? invoke("game_view", { id: s.id }) : invoke("pgn_view", { text: s.text, number: s.number ?? 0 })).then(
      (g) => {
        if (s !== source) return;
        game = g;
        ply = Math.min(s.ply ?? 0, g.moves.length);
        if (s.analyse) analyse();
      },
      (e) => (error = String(e)),
    );
  });
  $effect(() => {
    const stop = listen("progress", ({ payload: [stage, done, total] }) => busy && stage === "Analysing" && (busy = `${stage} ${done}/${total}`));
    return () => stop.then((f) => f());
  });

  async function analyse() {
    if (busy || !game) return;
    busy = "Analysing…";
    error = "";
    const mine = source;
    try {
      const found = await invoke("review_game", { text: game.pgn, number: game.number, depth: ui.depth });
      if (mine === source) analysis = found.review;
    } catch (e) {
      error = String(e);
    }
    busy = "";
  }

  const move = $derived(ply ? game?.moves[ply - 1] : null);
  const fen = $derived(game ? (move ? move.fen : game.start_fen) : START);
  const judged = $derived(ply ? analysis?.plies[ply - 1] : null);
  const position = $derived(analysis?.positions[ply]);
  const arrows = $derived([
    ...(notes && move ? move.arrows.map(([c, a, b]) => ({ path: [a, b], color: INK[c] ?? INK[2] })) : []),
    ...(judged?.best ? [{ path: judged.best, color: "#2f7fd1" }] : []),
  ]);
  const marks = $derived(notes && move ? move.squares.map(([c, sq]) => ({ sq, color: INK[c] ?? INK[2] })) : []);
  const comments = $derived(move && notes ? [...move.before, ...move.after] : []);

  const firstBlack = $derived(game?.start_fen.split(" ")[1] === "b");
  const firstNo = $derived(+(game?.start_fen.split(" ")[5] ?? 1) || 1);
  const num = (i) => {
    const k = i + (firstBlack ? 1 : 0);
    return `${firstNo + Math.floor(k / 2)}${k % 2 ? "…" : "."}`;
  };
  // a number before White's moves, and before Black's when something broke the flow
  const numbered = (i) => {
    if (!((i + (firstBlack ? 1 : 0)) % 2)) return true;
    const prev = game.moves[i - 1];
    return !prev || (notes && (prev.after.length || prev.variations.length || game.moves[i].before.length));
  };

  $effect(() => {
    ply;
    queueMicrotask(() => document.querySelector(".gv .mv[aria-current=step]")?.scrollIntoView({ block: "nearest" }));
  });
  const go = (n) => (ply = Math.max(0, Math.min(game?.moves.length ?? 0, n)));
  function key(e) {
    if (!active || !game || nav.settings || e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.target.closest?.("input,textarea")) return;
    const inWidget = e.target.closest?.("[role=radiogroup],[role=tablist],[role=listbox],[role=option]");
    if (inWidget && (e.key.startsWith("Arrow") || e.key === "Home" || e.key === "End")) return;
    if (e.key === "ArrowLeft") { e.preventDefault(); go(ply - 1); }
    else if (e.key === "ArrowRight") { e.preventDefault(); go(ply + 1); }
    else if (e.key === "Home") { e.preventDefault(); go(0); }
    else if (e.key === "End") { e.preventDefault(); go(game.moves.length); }
    else if (e.key === "f" || e.key === "F") flip = !flip;
  }

  const startFen = () => (game.start_fen === START ? null : game.start_fen);
  // the moves still to come are the plan to look for
  const similar = () => openExplorer(startFen(), game.moves.map((m) => m.san), ply, "similar");

  const gx = (i) => (i / Math.max(1, analysis.positions.length - 1)) * 340;
  const gy = (win) => 76 - win * 0.76;
  const points = $derived(analysis ? analysis.positions.map((p, i) => `${gx(i).toFixed(1)},${gy(p.win).toFixed(1)}`) : []);
  function graphClick(e) {
    const r = e.currentTarget.getBoundingClientRect();
    go(Math.round(((e.clientX - r.left) / r.width) * analysis.plies.length));
  }
</script>

<svelte:window onkeydown={key} />

<div class="head">
  <h1>Database<small>{game ? `${game.white} ${game.white_elo || ""} – ${game.black} ${game.black_elo || ""} · ${game.result} · ${game.event} ${game.date}` : "Loading the game…"}</small></h1>
  <div class="hx">
    <button class="btn" onclick={onback}>← Results</button>
    {#if game}
      {#if game.annotated}<Switch bind:checked={notes} label="Annotations" />{/if}
      <button class="btn" onclick={analyse} disabled={!!busy || !!analysis}>{busy || "Analyse"}</button>
      <button class="btn" onclick={similar}>Find similar</button>
    {/if}
  </div>
</div>

{#if error}<div class="panel error" style="margin-bottom:10px">{error}</div>{/if}

{#if game}
  <div class="ex gv" style="--bh: max(300px, min(calc(100vh - 34px - 230px), calc(100vw - var(--side) - 560px)))">
    <div class="boardcol">
      <div class="boardrow">
        {#if ui.evalbar && position}<EvalBar white={position.win} label={position.label} {flip} words="" />{/if}
        <div class="bw">
          <Board {fen} {flip} highlight={move ? [move.from, move.to] : []} {arrows} {marks}
            badge={judged && SHOWN.includes(judged.class) ? { sq: move.to, text: CLS[judged.class][0], color: CLS[judged.class][1] } : null} />
        </div>
        <div class="boardtools" role="group" aria-label="Board tools">
          <button class="icobtn xs" aria-label="Settings" title="Settings" onclick={() => (nav.settings = true)}>{@html TOOLS.gear}</button>
          <button class="icobtn xs" aria-label="Flip board" title="Flip board (F)" onclick={() => (flip = !flip)}>{@html TOOLS.flip}</button>
        </div>
      </div>
      <div class="stepctl" role="group" aria-label="Move controls" style="margin-top:8px">
        <button class="icobtn sm" aria-label="First position" onclick={() => go(0)}>⏮</button>
        <button class="icobtn sm" aria-label="Previous move" onclick={() => go(ply - 1)}>◀</button>
        <button class="icobtn sm" aria-label="Next move" onclick={() => go(ply + 1)}>▶</button>
        <button class="icobtn sm" aria-label="Last position" onclick={() => go(game.moves.length)}>⏭</button>
      </div>
    </div>

    <div class="rightcol"><div class="gvside">
      <section class="panel score" aria-label="Game record" translate="no" use:sb>
        {#if notes}{#each game.intro as t}<p>{t}</p>{/each}{/if}
        {#each game.moves as m, i}
          {#if notes}{#each m.before as t}<p>{t}</p>{/each}{/if}
          <button class="mv" aria-current={ply === i + 1 ? "step" : undefined} onclick={() => go(i + 1)}>{numbered(i) ? num(i) + " " : ""}{m.san}{notes ? m.nags.map((n) => NAG[n] ?? "").join("") : ""}{#if analysis && SHOWN.includes(analysis.plies[i].class)}<span class="gl" style="--c:{CLS[analysis.plies[i].class][1]};--t:{CLS[analysis.plies[i].class][2]}">{CLS[analysis.plies[i].class][0]}</span>{/if}</button>
          {#if notes}
            {#each m.after as t}<p>{t}</p>{/each}
            {#each m.variations as v}<div class="var">( {v} )</div>{/each}
          {/if}
        {/each}
        {game.result}
      </section>

      {#if analysis}
        <section class="panel" aria-label="Game summary">
          <table class="rvt">
            <thead><tr><th><span class="sr">Measure</span></th><th scope="col">{game.white}</th><th scope="col">{game.black}</th></tr></thead>
            <tbody>
              <tr><th scope="row">Accuracy</th><td><b>{analysis.white_accuracy}</b></td><td><b>{analysis.black_accuracy}</b></td></tr>
              {#each SHOWN as c}
                <tr><th scope="row"><span class="dot" style="background:{CLS[c][1]}"></span>{c === "Inaccuracy" ? "Inaccuracies" : c + "s"}</th><td>{analysis.white_counts[c] || 0}</td><td>{analysis.black_counts[c] || 0}</td></tr>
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
              {#each analysis.plies as p, i}
                {#if BAD.includes(p.class)}<circle cx={gx(i + 1)} cy={gy(analysis.positions[i + 1].win)} r="3.5" fill={CLS[p.class][1]} vector-effect="non-scaling-stroke" />{/if}
              {/each}
              <line x1={gx(ply)} x2={gx(ply)} y1="0" y2="76" stroke="#1cb0f6" stroke-width="3" vector-effect="non-scaling-stroke" />
            </svg>
          </div>
        </section>
      {/if}

      <section class="panel"><Lichess {fen} /></section>

      {#if judged || comments.length}
        <section class="panel callout" aria-live="polite">
          {#if judged}
            <span class="gl" style="--c:{CLS[judged.class][1]};--t:{CLS[judged.class][2]}" aria-hidden="true">{CLS[judged.class][0]}</span>
            <b>{num(ply - 1)} {judged.san}</b> · {judged.class}
            {#each judged.notes as n}<div>{n}</div>{/each}
            {#if judged.database}<div class="note">{judged.database}</div>{/if}
          {/if}
          {#each comments as c}<div translate="no">{c}</div>{/each}
        </section>
      {/if}
    </div></div>
  </div>
{/if}
