<script>
  import Board from "./Board.svelte";
  import Seg from "./ui/Seg.svelte";
  import Tabs from "./ui/Tabs.svelte";
  import Select from "./ui/Select.svelte";
  import FilePick from "./ui/FilePick.svelte";
  import Switch from "./ui/Switch.svelte";
  import { invoke, listen, moveNo, START } from "./lib.js";
  import { openExplorer, openReview } from "./store.svelte.js";
  import { sb } from "./sb.js";

  let { active = true } = $props();
  let site = $state(localStorage.getItem("chesslab.site") ?? "chess.com");
  let name = $state(localStorage.getItem("name") ?? "");
  let text = $state("");
  let speed = $state("");
  let since = $state("");
  let tab = $state("games");
  let found = $state(null);
  let checked = $state(0);
  let side = $state("all");
  let index = $state(0);
  let pos = $state({ fen: START });
  let busy = $state("");
  let error = $state("");

  // what the loaded games add up to
  const SPEEDS = ["bullet", "blitz", "rapid"];
  function tags(g) {
    const t = {};
    for (const m of g.matchAll(/\[(\w+) "([^"]*)"\]/g)) t[m[1]] = m[2];
    return t;
  }
  function speedOf(tc) {
    if (!tc) return "";
    const [base, inc = 0] = tc.split("+").map(Number);
    if (!(base >= 0)) return "";
    const v = base + 40 * inc;
    return v < 180 ? "bullet" : v < 480 ? "blitz" : "rapid";
  }
  const games = $derived.by(() => {
    if (!text) return [];
    const me = name.trim().toLowerCase();
    return text.split(/\n\s*\n(?=\[Event )/).map((raw) => {
      const t = tags(raw);
      const date = (t.UTCDate || t.Date || "").replaceAll(".", "-");
      const white = t.White?.toLowerCase() === me, black = t.Black?.toLowerCase() === me;
      const colour = white ? "w" : black ? "b" : "";
      const res = { "1-0": 1, "0-1": 0, "1/2-1/2": 0.5 }[t.Result]; // from White's side
      const score = !colour || res === undefined ? null : white ? res : 1 - res;
      const opening = t.Opening || (t.ECOUrl ? decodeURIComponent(t.ECOUrl.split("/").pop()).replaceAll("-", " ").replace(/ \d.*$/, "") : t.ECO || "");
      return { raw, t, date, colour, score, speed: speedOf(t.TimeControl), opening, opponent: white ? t.Black : t.White };
    }).filter((g) => (!since || !g.date || g.date >= since) && (!speed || g.speed === speed));
  });
  const mine = $derived(games.filter((g) => g.colour && g.score !== null));
  const stats = $derived.by(() => {
    const n = mine.length;
    const avg = (xs) => (xs.length ? Math.round((100 * xs.reduce((a, g) => a + g.score, 0)) / xs.length) : 0);
    const by = {};
    for (const g of mine) (by[g.opening || "Unknown"] ??= []).push(g);
    return {
      n,
      score: avg(mine),
      white: avg(mine.filter((g) => g.colour === "w")),
      black: avg(mine.filter((g) => g.colour === "b")),
      wins: mine.filter((g) => g.score === 1).length,
      draws: mine.filter((g) => g.score === 0.5).length,
      speeds: SPEEDS.map((s) => [s, mine.filter((g) => g.speed === s)]).filter(([, g]) => g.length).map(([s, g]) => [s, avg(g), g.length]),
      openings: Object.entries(by).sort((a, b) => b[1].length - a[1].length).slice(0, 5).map(([o, g]) => [o, g.length, avg(g)]),
    };
  });
  const loaded = $derived(text ? (text.match(/\[Event /g) || []).length : 0);

  $effect(() => {
    const stop = listen("progress", ({ payload: [stage, done, total] }) => {
      if (!busy) return;
      if (stage === "Checking your moves") busy = `${stage} ${done}/${total}`;
      else if (stage === "Downloading") busy = total ? `Downloading month ${done} of ${total}…` : `Downloading… ${done.toLocaleString()} games`;
    });
    return () => stop.then((f) => f());
  });
  // the trainer can mine puzzles from these games
  $effect(() => { invoke("set_games", { text }); });

  // ---- sync: games are kept between runs, and new ones fetched when this screen is opened ----
  let sync = $state(localStorage.getItem("chesslab.sync") === "1");
  let synced = $state("");
  let started = false;
  const chunks = (t) => t.split(/\n\s*\n(?=\[Event )/).map((g) => g.trim()).filter(Boolean);
  const when = (g) => {
    const t = tags(g);
    return Date.parse(`${(t.UTCDate || t.Date || "").replaceAll(".", "-")}T${t.UTCTime || "00:00:00"}Z`) || 0;
  };
  async function update() {
    const had = chunks(text || (await invoke("my_games_load")));
    if (had.length) text = had.join("\n\n");
    busy = "Downloading…";
    error = "";
    try {
      const newest = had.reduce((m, g) => Math.max(m, when(g)), 0);
      const known = new Set(had);
      const fresh = chunks(await invoke("download_games", { site, user: name, since: newest })).filter((g) => !known.has(g));
      if (fresh.length) {
        text = [...fresh, ...had].join("\n\n");
        await invoke("my_games_save", { text });
      }
      synced = fresh.length ? `${fresh.length.toLocaleString()} new games.` : "No new games.";
      busy = "";
      if (fresh.length) await run();
    } catch (e) {
      error = String(e);
    }
    busy = "";
  }
  function keep() {
    localStorage.setItem("chesslab.sync", sync ? "1" : "0");
    localStorage.setItem("chesslab.site", site);
    localStorage.setItem("name", name);
    if (sync && name.trim()) update();
  }
  $effect(() => {
    if (active && !started) {
      started = true;
      if (sync && name.trim()) update();
    }
  });

  async function download() {
    busy = "Downloading…";
    error = "";
    try {
      text = await invoke("download_games", { site, user: name });
      if (sync) await invoke("my_games_save", { text });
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
      [checked, found] = await invoke("find_leaks", { text, name: name.trim(), speed, since });
      index = 0;
      tab = "openings";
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
  const chip = (g) => (g.score === 1 ? "Won" : g.score === 0 ? "Lost" : g.score === 0.5 ? "Drew" : g.t.Result);
</script>

<div class="head"><h1>My games<small>Load your games, then see how you score and where you lose points</small></h1></div>
<div class="pad" use:sb>
  <div class="gm">
    <div class="stack">
      <section class="panel stack">
        <h2 style="margin:0">Load your games</h2>
        <div class="form f1">
          <div class="field"><label for="user">User name, as in the games</label><input id="user" class="inp" placeholder="e.g. magnus_c" bind:value={name} autocomplete="off" /></div>
          <div class="field"><span class="lbl">Site</span><Seg items={["chess.com", "lichess"]} bind:value={site} label="Site" /></div>
          <button class="btn" onclick={download} disabled={!!busy || !name.trim()} title="Sends the user name to that site and downloads every game">{busy.startsWith("Downloading") ? busy : "Download games"}</button>
        </div>
        <div class="hx">
          <Switch bind:checked={sync} label="Keep in sync" onchange={(v) => { sync = v; keep(); }} />
          <span class="small">{synced || "Fetches new games when you open this screen, and checks them."}</span>
        </div>
        <FilePick onload={(t) => (text = t)} />
        {#if loaded}<span class="small">{loaded.toLocaleString()} games loaded</span>{/if}
        <div class="form f2">
          <Select label="Speed" bind:value={speed} options={[{ value: "", text: "All" }, { value: "bullet", text: "Bullet" }, { value: "blitz", text: "Blitz" }, { value: "rapid", text: "Rapid" }]} />
          <div class="field"><label for="since">Since</label><input id="since" class="inp" placeholder="YYYY-MM-DD" inputmode="numeric" bind:value={since} autocomplete="off" /></div>
        </div>
        <button class="btn pri wide" onclick={run} disabled={!!busy || !text || !name.trim()}>{busy && !busy.startsWith("Downloading") ? busy : "Find my leaks"}</button>
        {#if error}<span class="error">{error}</span>{/if}
      </section>

      <section class="panel">
        <Tabs items={[{ value: "games", text: "Games" }, { value: "openings", text: "Openings" }, { value: "results", text: "Results" }]} bind:value={tab} label="My games sections" />
        <div role="tabpanel" style="padding-top:12px">
          {#if tab === "games"}
            {#if !games.length}<p class="mute">Load your games to list them here.</p>{:else}
              <ul class="rows">
                {#each games.slice(0, 300) as g}
                  <li><button class="leak" onclick={() => openReview(g.raw)}>
                    <i class:red={g.score === 0}>{chip(g)}</i>
                    <span><b>vs {g.opponent || "?"}</b> <small>· {g.t.TimeControl ?? ""} · {g.date}</small><br /><small>{g.opening || g.t.Event || ""}</small></span>
                    <span class="num">Review →</span>
                  </button></li>
                {/each}
              </ul>
              {#if games.length > 300}<p class="small">Showing the first 300 of {games.length.toLocaleString()} games.</p>{/if}
            {/if}
          {:else if tab === "openings"}
            {#if !found}<p class="mute">Press Find my leaks to check your repeated opening moves with the engine.</p>
            {:else}
              <div class="hx" style="justify-content:space-between;margin-bottom:10px">
                <Seg items={[{ value: "all", text: "Both colours" }, { value: "white", text: "As White" }, { value: "black", text: "As Black" }]} bind:value={side} onchange={() => (index = 0)} label="Colour" />
                <span class="small">{checked.toLocaleString()} games checked · ranked by expected points lost</span>
              </div>
              {#if leak}
                <div style="display:flex;gap:16px;flex-wrap:wrap">
                  <div style="width:min(300px,100%);aspect-ratio:1;position:relative"><Board fen={pos.fen} flip={!leak.white} arrows={[{ path: leak.played_squares, color: "#e8890c" }, { path: leak.better_squares, color: "#2f7fd1" }]} /></div>
                  <div style="flex:1;min-width:240px" class="stack">
                    <div><b>{moveNumber(leak)} {leak.played}</b> costs you <b class="red">{leak.win_before - leak.win_after} points</b> of winning chance</div>
                    <div class="small">Played {leak.times} times, scored {leak.score}%. Winning chances go from {leak.win_before}% to {leak.win_after}%.{#if leak.punishment} The punishment: {leak.punishment}{/if}</div>
                    <div><b style="color:#2f7fd1">Instead: {leak.better}</b><div class="small">{leak.instead}</div></div>
                    <div><button class="btn sm" onclick={() => openExplorer(null, [...leak.path])}>See the plans here →</button></div>
                  </div>
                </div>
                <ul class="rows" style="margin-top:12px">
                  {#each list as l, i}
                    <li><button class="leak" class:sel={l === leak} onclick={() => (index = i)}>
                      <i>{i + 1}</i>
                      <span>{l.path.map(moveNo).slice(-3).join(" ")} <b class="red">{l.played}</b><br /><small>{l.times} times · you scored {l.score}%</small></span>
                      <b class="num">{l.cost}</b>
                    </button></li>
                  {/each}
                </ul>
              {:else}<p>No move you repeated at least three times in the first 12 moves loses 5 points or more.</p>{/if}
            {/if}
          {:else}
            <p class="mute">Score by colour, speed and opening is in the statistics panel.</p>
          {/if}
        </div>
      </section>
    </div>

    <aside class="stack" aria-label="Overall game statistics">
      <section class="panel">
        <h2>Overall statistics</h2>
        <div class="tiles"><div class="tile">Games<b>{stats.n.toLocaleString()}</b></div><div class="tile">Score<b>{stats.n ? stats.score + "%" : "–"}</b></div><div class="tile">As White<b>{stats.n ? stats.white + "%" : "–"}</b></div><div class="tile">As Black<b>{stats.n ? stats.black + "%" : "–"}</b></div></div>
        {#if stats.n}
          <h3 class="sh">Results</h3>
          <div class="bar" role="img" aria-label="Wins {Math.round((100 * stats.wins) / stats.n)} percent, draws {Math.round((100 * stats.draws) / stats.n)} percent, losses {Math.round((100 * (stats.n - stats.wins - stats.draws)) / stats.n)} percent">
            <span class="w" style="width:{(100 * stats.wins) / stats.n}%"></span><span class="d" style="width:{(100 * stats.draws) / stats.n}%"></span><span class="b" style="width:{(100 * (stats.n - stats.wins - stats.draws)) / stats.n}%"></span>
          </div>
          <p class="small" style="margin-top:6px">{Math.round((100 * stats.wins) / stats.n)}% wins · {Math.round((100 * stats.draws) / stats.n)}% draws · {Math.round((100 * (stats.n - stats.wins - stats.draws)) / stats.n)}% losses</p>
          {#if stats.speeds.length}
            <h3 class="sh">Score by speed</h3>
            {#each stats.speeds as [s, v, n]}<div class="mrw"><span style="text-transform:capitalize">{s}</span><span class="meter" role="img" aria-label="{s} score {v} percent"><i style="width:{v}%"></i></span><b class="num">{v}%</b></div>{/each}
          {/if}
          {#if stats.openings.length}
            <h3 class="sh">Most played</h3>
            <ul class="rows">
              {#each stats.openings as [o, n, v]}<li style="display:flex;justify-content:space-between;align-items:center;padding:8px 2px"><span>{o}<br /><small>{n} games</small></span><b class="num">{v}%</b></li>{/each}
            </ul>
          {/if}
        {:else}<p class="small" style="margin-top:10px">Statistics appear once your games are loaded and your user name matches one of the players.</p>{/if}
      </section>
    </aside>
  </div>
</div>
