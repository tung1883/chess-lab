<script>
  import GameView from "./GameView.svelte";
  import FilePick from "./ui/FilePick.svelte";
  import Select from "./ui/Select.svelte";
  import Switch from "./ui/Switch.svelte";
  import { invoke, listen } from "./lib.js";
  import { nav } from "./store.svelte.js";
  import { sb } from "./sb.js";

  let { active = true } = $props();

  let q = $state({ player: "", event: "", eco: "", year_from: "", year_to: "", min_elo: "", result: "", annotated: false });
  let found = $state(null);
  let page = $state(0);
  let busy = $state(false);
  let linking = $state("");
  let error = $state("");
  let open = $state(null); // what the game view shows
  let pgnBox = $state(false);
  let text = $state("");
  let games = $state([]);
  let number = $state(0);
  let ticket = 0;

  async function run(p = 0) {
    const mine = ++ticket;
    busy = true;
    error = "";
    try {
      const r = await invoke("db_search", { query: { ...$state.snapshot(q), fen: null, sans: [] }, page: p });
      if (mine !== ticket) return;
      found = r;
      page = p;
    } catch (e) {
      error = String(e);
    }
    if (mine === ticket) busy = false;
  }
  let started = false;
  $effect(() => {
    if (active && !started) {
      started = true;
      run();
    }
  });

  // another screen asked for a game
  let seenN = 0;
  $effect(() => {
    const n = nav.open;
    if (n && n.n !== seenN) {
      seenN = n.n;
      open = { ...n };
    }
  });

  $effect(() => {
    const stop = listen("progress", ({ payload: [stage, done, total] }) => linking && stage === "linking annotations" && (linking = `Reading the database… ${Math.round((100 * done) / total)}%`));
    return () => stop.then((f) => f());
  });
  async function link() {
    linking = "Reading the database…";
    error = "";
    try {
      await invoke("link_games");
      await run(0);
    } catch (e) {
      error = String(e);
    }
    linking = "";
  }

  async function loadList() {
    games = await invoke("list_pgn", { text });
    number = 0;
  }
  const submit = (e) => {
    e.preventDefault();
    run(0);
  };
</script>

{#if open}
  <GameView source={open} {active} onback={() => (open = null)} />
{:else}
  <div class="head">
    <h1>Database<small>{found ? `${found.total.toLocaleString()} games · strongest first` : "Find and read games"}</small></h1>
    <div class="hx"><button class="btn" aria-pressed={pgnBox} onclick={() => (pgnBox = !pgnBox)}>Open PGN</button></div>
  </div>

  {#if error}<div class="panel error" style="margin-bottom:10px">{error}</div>{/if}

  <div class="pad" use:sb>
    <div class="stack">
      {#if pgnBox}
        <section class="panel stack">
          <FilePick onload={(t) => { text = t; loadList(); }} />
          <div class="field"><label for="pgn-text">or paste a PGN</label><textarea id="pgn-text" class="inp" rows="6" placeholder="[Event …]&#10;1. e4 e5 …" bind:value={text} oninput={loadList}></textarea></div>
          {#if games.length > 1}<Select label="Game" bind:value={number} options={games.map((g, i) => ({ value: i, text: g }))} />{/if}
          <div class="hx"><button class="btn pri" disabled={!games.length} onclick={() => (open = { text, number })}>Open</button></div>
        </section>
      {/if}

      <form class="panel stack" onsubmit={submit}>
        <div class="form" style="grid-template-columns:repeat(4, 1fr)">
          <div class="field"><label for="d-player">Player name contains</label><input id="d-player" class="inp" placeholder="e.g. Carlsen" bind:value={q.player} /></div>
          <div class="field"><label for="d-event">Event contains</label><input id="d-event" class="inp" placeholder="e.g. Tata" bind:value={q.event} /></div>
          <div class="field"><label for="d-eco">Opening code</label><input id="d-eco" class="inp" placeholder="e.g. C67" bind:value={q.eco} /></div>
          <div class="field"><label for="d-elo">Rated at least</label><input id="d-elo" class="inp" inputmode="numeric" placeholder="e.g. 2400" bind:value={q.min_elo} /></div>
          <div class="field"><label for="d-y1">From year</label><input id="d-y1" class="inp" inputmode="numeric" placeholder="e.g. 2010" bind:value={q.year_from} /></div>
          <div class="field"><label for="d-y2">To year</label><input id="d-y2" class="inp" inputmode="numeric" placeholder="e.g. 2024" bind:value={q.year_to} /></div>
          <Select label="Result" bind:value={q.result} options={[{ value: "", text: "Any result" }, { value: "1-0", text: "1-0" }, { value: "1/2-1/2", text: "½-½" }, { value: "0-1", text: "0-1" }]} />
        </div>
        <div class="hx">
          <button class="btn pri" type="submit" disabled={busy}>{busy ? "Searching…" : "Search"}</button>
          {#if found && !found.needs_link}<Switch bind:checked={q.annotated} label="Annotated only" />{/if}
          <span class="small">To search by position, use the Games tab in the Explorer.</span>
        </div>
      </form>

      {#if found?.needs_link}
        <section class="panel hx">
          <span>To show annotations, the app reads your database once more to match it with the index. This takes a few minutes.</span>
          <button class="btn" onclick={link} disabled={!!linking}>{linking || "Prepare annotations"}</button>
        </section>
      {/if}

      {#if found}
        <section class="panel">
          <table class="games">
            <thead><tr><th>White</th><th></th><th>Black</th><th></th><th>Result</th><th>ECO</th><th>Event</th><th>Year</th><th>Notes</th></tr></thead>
            <tbody>
              {#each found.rows as r}
                <tr onclick={() => (open = { id: r.id })}>
                  <td translate="no"><button class="link">{r.white}</button></td><td class="num">{r.white_elo || ""}</td>
                  <td translate="no">{r.black}</td><td class="num">{r.black_elo || ""}</td>
                  <td>{r.result}</td><td>{r.eco}</td><td translate="no">{r.event}</td><td>{r.year || "?"}</td>
                  <td>{#if r.annotated}<span class="chip">notes</span>{/if}</td>
                </tr>
              {/each}
            </tbody>
          </table>
          <div class="hx" style="margin-top:10px">
            <button class="btn sm" disabled={page === 0 || busy} onclick={() => run(page - 1)}>Previous</button>
            <span class="small">page {page + 1} of {Math.max(1, Math.ceil(found.total / 50))}</span>
            <button class="btn sm" disabled={(page + 1) * 50 >= found.total || busy} onclick={() => run(page + 1)}>Next</button>
          </div>
        </section>
      {/if}
    </div>
  </div>
{/if}
