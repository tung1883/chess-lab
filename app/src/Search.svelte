<script>
  import Board from "./Board.svelte";
  import PIECES from "./pieces.js";
  import { invoke, START, pieces, placement, pct, moveNo } from "./lib.js";

  let { onexplore, onreview } = $props();
  let line = $state([]);
  let fen = $state(null);
  let pos = $state({ fen: START, legal: [], last: null, line: [] });
  let editing = $state(false);
  let board = $state({});
  let turn = $state("w");
  let brush = $state("P");
  let fenText = $state("");
  let search = $state({ min_elo: 0, year_from: 0, year_to: 0, player: "", result: "" });
  let found = $state(null);
  let page = $state(0);
  let error = $state("");
  let busy = $state(false);
  let game = $state(null);

  async function load(sans, start) {
    try {
      pos = await invoke("position", { fen: start, sans });
      error = "";
    } catch (e) {
      error = String(e);
    }
  }
  $effect(() => { load($state.snapshot(line), fen); });

  function edit() {
    board = pieces(pos.fen);
    turn = pos.fen.split(" ")[1];
    editing = true;
    game = null;
    found = null;
  }
  function paint(q) {
    const next = { ...board };
    if (brush && next[q] !== brush) next[q] = brush;
    else delete next[q];
    board = next;
  }
  /** Castling rights follow from kings and rooks standing at home. */
  function castling() {
    const has = (q, p) => board[q] === p;
    return ((has(4, "K") && has(7, "R") ? "K" : "") + (has(4, "K") && has(0, "R") ? "Q" : "") +
      (has(60, "k") && has(63, "r") ? "k" : "") + (has(60, "k") && has(56, "r") ? "q" : "")) || "-";
  }
  async function useSetup(text) {
    try {
      await invoke("position", { fen: text, sans: [] });
      fen = text;
      line = [];
      editing = false;
      error = "";
      found = null;
    } catch (e) {
      error = String(e);
    }
  }

  async function run(p = 0) {
    busy = true;
    error = "";
    game = null;
    try {
      found = await invoke("search_games", { fen, sans: $state.snapshot(line), search: $state.snapshot(search), page: p });
      page = p;
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }
  async function open(row) {
    try {
      const text = await invoke("game_pgn", { id: row.id });
      const body = text.slice(text.indexOf("\n\n")).trim();
      const sans = body.split(/\s+/).filter((t) => !/^(\d+\.+|1-0|0-1|1\/2-1\/2|\*)$/.test(t));
      const start = text.match(/\[FEN "([^"]+)"\]/)?.[1] ?? null;
      game = { row, text, sans, start, ply: row.ply, pos: await invoke("position", { fen: start, sans: sans.slice(0, row.ply) }) };
    } catch (e) {
      error = String(e);
    }
  }
  async function step(ply) {
    ply = Math.max(0, Math.min(game.sans.length, ply));
    game = { ...game, ply, pos: await invoke("position", { fen: game.start, sans: game.sans.slice(0, ply) }) };
  }
</script>

{#if error}<div class="panel error">{error}</div>{/if}
<div class="main">
  <div class="left">
    {#if game}
      <div class="big">{game.row.white} – {game.row.black}</div>
      <Board fen={game.pos.fen} highlight={game.pos.last ?? []} />
      <div class="row">
        <button onclick={() => step(0)}>⏮</button>
        <button onclick={() => step(game.ply - 1)}>◀</button>
        <button onclick={() => step(game.ply + 1)}>▶</button>
        <button onclick={() => step(game.sans.length)}>⏭</button>
        <button onclick={() => onreview(game.text)}>Review</button>
        <button onclick={() => navigator.clipboard.writeText(game.text)}>Copy PGN</button>
        <button onclick={() => (game = null)}>Close</button>
      </div>
      <div class="panel small">{game.sans.slice(0, game.ply).map(moveNo).join(" ")}</div>
    {:else if editing}
      <Board fen={`${placement(board)} ${turn} - - 0 1`} onsquare={paint} />
      <div class="row">
        {#each "KQRBNPkqrbnp" as p}
          <button class="piece" class:on={brush === p} onclick={() => (brush = p)} aria-label={p}>
            <svg viewBox="0 0 45 45" width="34" height="34">{@html PIECES[p]}</svg>
          </button>
        {/each}
        <button class:on={brush === ""} onclick={() => (brush = "")}>Erase</button>
      </div>
      <div class="row">
        <button onclick={() => (board = {})}>Clear board</button>
        <label>To move <select bind:value={turn}><option value="w">White</option><option value="b">Black</option></select></label>
        <button class="on" onclick={() => useSetup(`${placement(board)} ${turn} ${castling()} - 0 1`)}>Use this position</button>
        <button onclick={() => (editing = false)}>Cancel</button>
      </div>
    {:else}
      <Board fen={pos.fen} highlight={pos.last ?? []} legal={pos.legal} onmove={(m) => { line = [...pos.line, m.san]; found = null; }} />
      <div class="row">
        <button onclick={() => (line = line.slice(0, -1))}>◀ Back</button>
        <button onclick={() => { fen = null; line = []; found = null; }}>Start position</button>
        <button onclick={edit}>Edit board</button>
      </div>
      <div class="small">{pos.line.join(" ") || "Make moves, edit the board or paste a FEN."}</div>
    {/if}
  </div>
  <div class="side">
    <div class="panel">
      <div class="row nowrap"><input placeholder="FEN" bind:value={fenText} /><button onclick={() => useSetup(fenText)}>Load FEN</button></div>
      <div class="row">
        <input placeholder="Player name contains" bind:value={search.player} />
        <label>Rated ≥ <input type="number" class="num-in" bind:value={search.min_elo} /></label>
        <label>Years <input type="number" class="num-in" bind:value={search.year_from} /> – <input type="number" class="num-in" bind:value={search.year_to} /></label>
        <select bind:value={search.result}><option value="">Any result</option><option>1-0</option><option>1/2-1/2</option><option>0-1</option></select>
      </div>
      <div class="row">
        <button class="on" onclick={() => run(0)} disabled={busy}>{busy ? "Searching…" : "Search"}</button>
        <button onclick={() => onexplore(fen, $state.snapshot(line))}>Open in explorer</button>
      </div>
    </div>
    {#if found}
      <div class="panel">
        <b>{found.total.toLocaleString()} games</b>
        <div class="small">White wins {pct(found.results[0], found.total)}% · draws {pct(found.results[1], found.total)}% · Black wins {pct(found.results[2], found.total)}%</div>
        <div class="scroll tall">
          {#each found.rows as r}
            <button class="grow" class:sel={game?.row.id === r.id} onclick={() => open(r)}>
              <span>{r.white} <small>{r.white_elo || ""}</small></span>
              <span>{r.black} <small>{r.black_elo || ""}</small></span>
              <b>{r.result}</b><span class="small">{r.year || "?"}</span><span class="small">{r.event}</span>
            </button>
          {/each}
        </div>
        <div class="row">
          <button disabled={page === 0 || busy} onclick={() => run(page - 1)}>Previous</button>
          <span class="small">page {page + 1} of {Math.max(1, Math.ceil(found.total / 50))} · strongest first</span>
          <button disabled={(page + 1) * 50 >= found.total || busy} onclick={() => run(page + 1)}>Next</button>
        </div>
      </div>
    {/if}
  </div>
</div>
