<script>
  import Board from "./Board.svelte";
  import { invoke, listen, moveNo, fileText, START } from "./lib.js";

  let { onexplore } = $props();
  let site = $state("chess.com");
  let name = $state(localStorage.getItem("name") ?? "");
  let text = $state("");
  let speed = $state("");
  let since = $state("");
  let found = $state(null);
  let games = $state(0);
  let side = $state("all");
  let index = $state(0);
  let pos = $state({ fen: START });
  let busy = $state("");
  let error = $state("");

  $effect(() => {
    const stop = listen("progress", ({ payload: [stage, done, total] }) => busy && stage === "Checking your moves" && (busy = `${stage} ${done}/${total}`));
    return () => stop.then((f) => f());
  });

  async function download() {
    busy = "Downloading…";
    error = "";
    try {
      text = await invoke("download_games", { site, user: name });
      if (!text.trim()) error = "No games came back.";
    } catch (e) {
      error = String(e);
    }
    busy = "";
  }
  async function run() {
    busy = "Reading games…";
    error = "";
    found = null;
    localStorage.setItem("name", name);
    try {
      [games, found] = await invoke("find_leaks", { text, name: name.trim(), speed, since });
      index = 0;
    } catch (e) {
      error = String(e);
    }
    busy = "";
  }

  const list = $derived((found ?? []).filter((l) => side === "all" || (side === "white") === l.white));
  const leak = $derived(list[Math.min(index, list.length - 1)]);
  $effect(() => {
    if (leak) invoke("position", { fen: null, sans: $state.snapshot(leak.path) }).then((p) => (pos = p));
  });
  const moveNumber = (l) => `${Math.floor(l.path.length / 2) + 1}${l.white ? "." : "..."}`;
</script>

<div class="panel">
  <div class="row">
    <input class="short" placeholder="Your user name, as in the games" bind:value={name} />
    <select bind:value={site}><option>chess.com</option><option>lichess</option></select>
    <button onclick={download} disabled={!!busy || !name.trim()} title="Sends the user name to that site">Download games</button>
    <span class="small">or</span>
    <input type="file" accept=".pgn" onchange={async (e) => (text = await fileText(e))} />
    <span class="small">{text ? `${(text.match(/\[Event /g) || []).length.toLocaleString()} games loaded` : ""}</span>
  </div>
  <div class="row">
    <label>Speed <select bind:value={speed}><option value="">All</option><option>bullet</option><option>blitz</option><option>rapid</option></select></label>
    <label>Since <input type="date" bind:value={since} /></label>
    <button class="on" onclick={run} disabled={!!busy || !text || !name.trim()}>{busy || "Find my leaks"}</button>
  </div>
</div>
{#if error}<div class="panel error">{error}</div>{/if}

{#if found}
  <div class="row between">
    <div class="row">
      {#each [["all", "Both colours"], ["white", "As White"], ["black", "As Black"]] as [v, t]}
        <button class:on={side === v} onclick={() => { side = v; index = 0; }}>{t}</button>
      {/each}
    </div>
    <span class="small">{games.toLocaleString()} games checked · ranked by expected points lost</span>
  </div>
  {#if leak}
    <div class="main">
      <div class="left">
        <Board fen={pos.fen} flip={!leak.white}
          arrows={[{ path: leak.played_squares, color: "#ca3431" }, { path: leak.better_squares, color: "#81b64c" }]} />
        <div class="small">Red is what you play. Green is the engine's choice.</div>
      </div>
      <div class="side">
        <div class="panel">
          <div class="big">{moveNumber(leak)} {leak.played} costs you {leak.win_before - leak.win_after} points of winning chance</div>
          <div>You played it {leak.times} times and scored {leak.score}%. Winning chances go from {leak.win_before}% to {leak.win_after}%.</div>
          {#if leak.punishment}<div>The punishment: {leak.punishment}</div>{/if}
        </div>
        <div class="panel">
          <b class="green">Instead: {leak.better}</b>
          <div>{leak.instead}</div>
          <div class="row"><button onclick={() => onexplore(null, [...leak.path])}>See the plans here →</button></div>
        </div>
        <div class="panel">
          <b>Your leaks, costliest first</b>
          <div class="scroll tall">
            {#each list as l, i}
              <button class="plan" class:sel={l === leak} onclick={() => (index = i)}>
                <i style="background:{l.white ? '#f1f0ee' : '#111'};color:{l.white ? '#111' : '#fff'}">{i + 1}</i>
                <span>{l.path.map(moveNo).slice(-3).join(" ")} <b class="red">{l.played}</b><small>{l.times} times · you scored {l.score}%</small></span>
                <b>{l.cost}</b>
              </button>
            {/each}
          </div>
        </div>
      </div>
    </div>
  {:else}
    <div class="panel">No move you repeated at least three times in the first 12 moves loses 5 points or more.</div>
  {/if}
{/if}
