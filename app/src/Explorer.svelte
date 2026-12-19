<script>
  import { untrack } from "svelte";
  import Board from "./Board.svelte";
  import EvalBar from "./ui/EvalBar.svelte";
  import Seg from "./ui/Seg.svelte";
  import Tabs from "./ui/Tabs.svelte";
  import Switch from "./ui/Switch.svelte";
  import Select from "./ui/Select.svelte";
  import SetupDialog from "./SetupDialog.svelte";
  import Similar from "./Similar.svelte";
  import Lichess from "./Lichess.svelte";
  import { invoke, B, W, START, pct } from "./lib.js";
  import { nav, ui, openGame } from "./store.svelte.js";
  import { sb } from "./sb.js";
  import { TOOLS } from "./icons.js";

  let { active = true } = $props();

  // the game being explored: `full` is the furthest line, `ply` how far along it we are
  let full = $state([]);
  let ply = $state(0);
  let startFen = $state(null);
  let flip = $state(false);
  let elo = $state(2200);
  let picked = $state(null);
  let tab = $state("moves");
  let auto = $state(true);
  let pinned = $state("opening");
  let pos = $state({ fen: START, legal: [], last: null, line: [] });
  let data = $state(null);
  let evalText = $state("");
  let error = $state("");
  let busy = $state(false);
  let setup = $state(false);
  let ticket = 0;
  const line = $derived(full.slice(0, ply));

  // another screen asked to open a position
  let seenN = 0;
  $effect(() => {
    const n = nav.explore;
    if (n && n.n !== seenN) {
      seenN = n.n;
      startFen = n.fen;
      full = [...n.sans];
      ply = n.ply ?? full.length;
      if (n.tab) tab = n.tab;
    }
  });

  async function load(sans, fen, minElo) {
    const mine = ++ticket;
    picked = null;
    error = "";
    busy = true;
    try {
      const at = await invoke("position", { fen, sans });
      if (mine !== ticket) return;
      pos = at;
      evalText = "";
      invoke("evaluate", { fen: at.fen }).then((v) => mine === ticket && (evalText = v), () => {});
      const found = await invoke("explore_position", { fen, sans, minElo });
      if (mine !== ticket) return;
      data = found;
    } catch (e) {
      if (mine === ticket) {
        error = String(e);
        data = null;
      }
    } finally {
      if (mine === ticket) busy = false;
    }
  }
  $effect(() => { load($state.snapshot(line), startFen, elo); });

  const total = $derived(data ? data.games : 0);

  // evaluation bar
  const evalWhite = $derived.by(() => {
    if (!evalText) return 50;
    if (evalText.startsWith("#")) return +evalText.slice(1) > 0 ? 100 : 0;
    return 50 + 50 * Math.tanh(parseFloat(evalText) / 3);
  });
  const evalWords = $derived.by(() => {
    const v = parseFloat(evalText);
    if (!evalText) return "";
    if (evalText.startsWith("#")) return +evalText.slice(1) > 0 ? "White is winning by force" : "Black is winning by force";
    return Math.abs(v) < 0.3 ? "equal" : Math.abs(v) < 1 ? (v > 0 ? "White slightly better" : "Black slightly better") : v > 0 ? "White better" : "Black better";
  });

  // the phase of the game, from what is left on the board
  const pieceCount = $derived((pos.fen.split(" ")[0].match(/[qrbnQRBN]/g) ?? []).length);
  const detected = $derived(pieceCount <= 6 ? "end" : pieceCount <= 10 ? "middle" : "opening");
  const phase = $derived(auto ? detected : pinned);
  const PHASES = [{ value: "opening", text: "Opening" }, { value: "middle", text: "Middlegame" }, { value: "end", text: "Endgame" }];
  const phaseName = $derived(PHASES.find((p) => p.value === phase).text);
  const sub = $derived(auto ? `${phaseName} · auto-detected: ${pieceCount} pieces left${pieceCount > 10 ? ", still in the book" : ""}` : `${phaseName} · pinned by you (Auto is off)`);
  const PHASE_TAB = { opening: "moves", middle: "plans", end: "moves" };
  $effect(() => {
    const p = phase;
    untrack(() => tab !== "similar" && (tab = PHASE_TAB[p]));
  });
  const phaseNote = $derived(
    phase === "opening" ? `Exact-position statistics from ${total.toLocaleString()} games.`
    : phase === "middle" ? "The exact position rarely repeats now. Plans come from the games that reached it; structures group games by pawn structure in the first 10 moves."
    : "Statistics by material aren't built yet, so this shows only games that reached this exact position.",
  );

  // the move record
  const firstBlack = $derived(startFen?.split(" ")[1] === "b");
  const startNo = $derived(+(startFen?.split(" ")[5] ?? 1) || 1);
  const rows = $derived.by(() => {
    const out = [];
    let i = 0, no = startNo;
    if (firstBlack && full.length) { out.push({ no, w: null, b: 0 }); i = 1; no++; }
    for (; i < full.length; i += 2, no++) out.push({ no, w: i, b: i + 1 < full.length ? i + 1 : null });
    return out;
  });
  $effect(() => {
    ply;
    queueMicrotask(() => document.querySelector(".ex .mv[aria-current=step]")?.scrollIntoView({ block: "nearest" }));
  });

  const go = (n) => (ply = Math.max(0, Math.min(full.length, n)));
  const play = (m) => {
    full = [...full.slice(0, ply), m.san];
    ply = full.length;
  };
  function reset() {
    startFen = null;
    full = [];
    ply = 0;
  }
  function key(e) {
    if (!active || nav.settings || setup || e.ctrlKey || e.altKey || e.metaKey) return;
    if (e.target.closest?.("input,textarea")) return;
    // arrows and Home/End belong to a radio group, tab list or listbox when one has the focus
    const inWidget = e.target.closest?.("[role=radiogroup],[role=tablist],[role=listbox],[role=option]");
    if (inWidget && (e.key.startsWith("Arrow") || e.key === "Home" || e.key === "End")) return;
    if (e.key === "ArrowLeft") { e.preventDefault(); go(ply - 1); }
    else if (e.key === "ArrowRight") {
      e.preventDefault();
      if (ply < full.length) go(ply + 1);
      else if (data?.moves[0] && !busy) play(data.moves[0]);
    } else if (e.key === "Home") { e.preventDefault(); go(0); }
    else if (e.key === "End") { e.preventDefault(); go(full.length); }
    else if (e.key === "f" || e.key === "F") flip = !flip;
    else if (e.key === "a" || e.key === "A") auto = !auto;
  }

  // structures are read at move 12, so they only mean something in the first 10 moves
  let groups = $state(null);
  let chosen = $state(0);
  let shownSides = $state("both");
  let groupTicket = 0;
  const early = $derived(pos.line.length <= 19);
  async function loadGroups(sans, fen, minElo) {
    const mine = ++groupTicket;
    groups = null;
    chosen = 0;
    try {
      const found = await invoke("structures", { fen, sans, minElo });
      if (mine === groupTicket) groups = found;
    } catch (e) {
      if (mine === groupTicket) error = String(e);
    }
  }
  $effect(() => {
    if (tab === "structures") loadGroups($state.snapshot(line), startFen, elo);
  });
  const group = $derived(groups?.groups[chosen]);
  const listed = (routes) => routes.map((r) => `${r.text} ${r.pct}%`).join(", ") || "no piece moves this often";

  // arrows on the board follow the open tab
  const sel = $derived(picked && data?.plans ? data.plans[picked.slice(0, 5)][+picked.slice(5)] : null);
  function steps(plan, color) {
    const arrows = [], nums = [];
    plan?.steps.forEach((s, i) => {
      arrows.push({ path: [s.from, s.to], color });
      nums.push({ sq: s.to, n: i + 1, color });
    });
    return { arrows, nums };
  }
  const drawn = $derived.by(() => {
    if (tab === "structures" && group) {
      return { nums: [], arrows: [["white", W], ["black", B]].filter(([s]) => shownSides === "both" || shownSides === s).flatMap(([side, color]) => group[side].map((r) => ({ path: r.path, color }))) };
    }
    if (tab === "plans") {
      if (sel) return steps(sel, picked.startsWith("white") ? W : B);
      const top = [steps(data?.plans?.white[0], W), steps(data?.plans?.black[0], B)];
      return { arrows: top.flatMap((t) => t.arrows), nums: top.flatMap((t) => t.nums) };
    }
    if (tab === "moves") {
      return { nums: [], arrows: (data?.moves ?? []).slice(0, 3).map((m) => ({ path: [m.from, m.to], color: W })) };
    }
    return { nums: [], arrows: [] };
  });

  // games that reached this position
  let search = $state({ min_elo: "", year_from: "", year_to: "", player: "", result: "" });
  let found = $state(null);
  let page = $state(0);
  let searching = $state(false);
  async function run(p = 0) {
    searching = true;
    error = "";
    try {
      found = await invoke("search_games", { fen: startFen, sans: $state.snapshot(line), search: { ...$state.snapshot(search), min_elo: +search.min_elo || 0, year_from: +search.year_from || 0, year_to: +search.year_to || 0 }, page: p });
      page = p;
    } catch (e) {
      error = String(e);
    }
    searching = false;
  }
  $effect(() => {
    // a new position makes old results stale
    pos.fen;
    untrack(() => (found = null));
  });
</script>

<svelte:window onkeydown={key} />

<div class="head">
  <h1>Explorer<small>{sub}</small></h1>
  <div class="autobox">
    <Switch bind:checked={auto} label="Auto">{#snippet children()} <span class="kbd">A</span>{/snippet}</Switch>
    <Seg items={PHASES} value={phase} onchange={(v) => { auto = false; pinned = v; }} label="Phase" />
    <Select chunky label="Players rated" bind:value={elo} options={[{ value: 0, text: "any" }, { value: 2000, text: "2000+" }, { value: 2200, text: "2200+" }, { value: 2500, text: "2500+" }]} />
  </div>
</div>

{#if error}<div class="panel error" style="margin-bottom:10px">{error}</div>{/if}

<div class="ex" style="--bh: max(300px, min(calc(100vh - 34px - 150px), calc(100vw - var(--side) - 560px)))">
  <div class="boardcol">
    <div class="boardrow">
      {#if ui.evalbar}<EvalBar white={evalWhite} label={evalText} {flip} words={evalWords} />{/if}
      <div class="bw"><Board fen={pos.fen} {flip} highlight={pos.last ?? []} legal={pos.legal} onmove={play} {...drawn} /></div>
      <div class="boardtools" role="group" aria-label="Board tools">
        <button class="icobtn xs" aria-label="Settings" title="Settings" onclick={() => (nav.settings = true)}>{@html TOOLS.gear}</button>
        <button class="icobtn xs" aria-label="Flip board" title="Flip board (F)" onclick={() => (flip = !flip)}>{@html TOOLS.flip}</button>
        <button class="icobtn xs" aria-label="Set up a position" title="Set up a position" onclick={() => (setup = true)}>{@html TOOLS.edit}</button>
      </div>
    </div>
  </div>

  <div class="rightcol"><div class="rc">
    <section class="panel rec" aria-label="Move record">
      <div class="rhead">
        <h2>{data?.name ?? "…"}<small style="display:block;font-size:13px">{busy ? "Looking…" : `${total.toLocaleString()} games`}</small></h2>
        <div class="stepctl" role="group" aria-label="Move controls">
          <button class="icobtn sm" aria-label="First position" onclick={() => go(0)}>⏮</button>
          <button class="icobtn sm" aria-label="Previous move" onclick={() => go(ply - 1)}>◀</button>
          <button class="icobtn sm" aria-label="Next move" onclick={() => go(ply + 1)}>▶</button>
          <button class="icobtn sm" aria-label="Last position" onclick={() => go(full.length)}>⏭</button>
        </div>
      </div>
      <div class="mlist" role="group" aria-label="Moves" use:sb>
        {#each rows as r}
          <div class="mrow">
            <span class="n">{r.no}.</span>
            {#if r.w !== null}<button class="mv" aria-current={ply === r.w + 1 ? "step" : undefined} onclick={() => go(r.w + 1)}>{full[r.w]}</button>{:else}<span></span>{/if}
            {#if r.b !== null}<button class="mv" aria-current={ply === r.b + 1 ? "step" : undefined} onclick={() => go(r.b + 1)}>{full[r.b]}</button>{/if}
          </div>
        {/each}
      </div>
    </section>

    <section class="panel an">
      <div class="lichess-bar"><Lichess fen={pos.fen} /></div>
      <Tabs items={[{ value: "moves", text: "Next moves" }, { value: "plans", text: "Plans" }, { value: "structures", text: "Structures" }, { value: "games", text: "Games" }, { value: "similar", text: "Similar" }]} bind:value={tab} label="Analysis" />
      <div class="anbody" role="tabpanel" tabindex="0" aria-label="Analysis" use:sb>
        <p class="small" style="margin-bottom:8px">{phaseNote}</p>
        {#if tab === "moves"}
          {#if data?.moves.length}
            <ul class="rows">
              {#each data.moves as m}
                <li><button class="row" onclick={() => play(m)}>
                  <b>{m.san}</b>
                  <span class="num">{m.games.toLocaleString()}</span>
                  <span class="bar" role="img" aria-label="White {pct(m.results[0], m.games)}%, draw {pct(m.results[1], m.games)}%, Black {pct(m.results[2], m.games)}%">
                    <span class="w" style="width:{(100 * m.results[0]) / m.games}%"></span><span class="d" style="width:{(100 * m.results[1]) / m.games}%"></span><span class="b" style="width:{(100 * m.results[2]) / m.games}%"></span>
                  </span>
                  <span class="num">{m.games / total < 0.01 ? "<1" : pct(m.games, total)}%</span>
                </button></li>
              {/each}
            </ul>
          {:else}<div class="small">{busy ? "Looking…" : "No games continue from here."}</div>{/if}
        {:else if tab === "plans"}
          {#if data?.plans}
            {#each [["white", "White plans", ""], ["black", "Black plans", "bl"]] as [side, title, cls]}
              <h3 class="sh" style="margin-top:6px">{title}</h3>
              {#each data.plans[side] as p, i}
                <button class="plan {cls}" aria-pressed={picked === side + i} onclick={() => (picked = picked === side + i ? null : side + i)}>
                  <i>{"ABCDEF"[i]}</i>
                  <span>{p.steps.map((s) => s.text).join(" → ")}<br /><small>done by move {p.done_by} · White score {p.white_score}%</small></span>
                  <b class="num">{p.pct}%</b>
                </button>
              {:else}<div class="small" style="margin-bottom:8px">No plan appears in 10% of games.</div>{/each}
            {/each}
            <div class="small">Plans come from {data.plans.games.toLocaleString()} of these games, over the next 12 moves. Click one to see it on the board.</div>
          {:else if data}<div class="small">Fewer than 20 games reach this position, too few to mine plans.</div>{/if}
        {:else if tab === "structures"}
          {#if pos.line.length === 0 && !startFen}<div class="small">From the start position the games are too mixed to group. Play a first move or two.</div>
          {:else if !early}<div class="small">Structures are grouped in the first 10 moves. Further on, use the plans.</div>
          {:else if !groups}<div class="small">Grouping games…</div>
          {:else if !groups.groups.length}<div class="small">Too few games reach this position to group them.</div>
          {:else}
            <h3 class="sh" style="margin-top:0">Pawn structure at move 12</h3>
            {#each groups.groups as g, i}
              <button class="plan" class:sel2={i === chosen} style="grid-template-columns:1fr 44px" onclick={() => (chosen = i)}>
                <span>{g.name}<br /><small>White scores {g.white_score}% ± {g.margin} · {g.games.toLocaleString()} games sampled</small></span><b class="num">{g.pct}%</b>
              </button>
            {/each}
            <div class="small" style="margin-bottom:10px">{groups.other_pct}% of {groups.games.toLocaleString()} sampled games are in smaller structures.</div>
            {#if group}
              <p><b style="color:#b86200">White usually gets to</b> {listed(group.white)}</p>
              <p style="margin-top:6px"><b style="color:#1899d6">Black usually gets to</b> {listed(group.black)}</p>
              <div style="margin-top:10px"><Seg items={[{ value: "both", text: "Both" }, { value: "white", text: "White" }, { value: "black", text: "Black" }]} bind:value={shownSides} label="Show arrows for" /></div>
            {/if}
          {/if}
        {:else if tab === "similar"}
          <Similar fen={startFen} sans={line} plan={full.slice(ply)} />
        {:else}
          <div class="stack" style="gap:10px">
            <div class="field"><label for="g-player">Player name contains</label><input id="g-player" class="inp" placeholder="e.g. Carlsen" bind:value={search.player} /></div>
            <div class="form" style="grid-template-columns:repeat(3, 1fr)">
              <div class="field"><label for="g-elo">Rated at least</label><input id="g-elo" class="inp" inputmode="numeric" placeholder="e.g. 2400" bind:value={search.min_elo} /></div>
              <div class="field"><label for="g-y1">From year</label><input id="g-y1" class="inp" inputmode="numeric" placeholder="e.g. 2010" bind:value={search.year_from} /></div>
              <div class="field"><label for="g-y2">To year</label><input id="g-y2" class="inp" inputmode="numeric" placeholder="e.g. 2024" bind:value={search.year_to} /></div>
            </div>
            <div class="form" style="grid-template-columns:1fr auto">
              <Select label="Result" bind:value={search.result} options={[{ value: "", text: "Any result" }, { value: "1-0", text: "1-0" }, { value: "1/2-1/2", text: "½-½" }, { value: "0-1", text: "0-1" }]} />
              <button class="btn pri" onclick={() => run(0)} disabled={searching}>{searching ? "Searching…" : "Search"}</button>
            </div>
            {#if found}
              <div><b>{found.total.toLocaleString()} games</b> <span class="small">White wins {pct(found.results[0], found.total)}% · draws {pct(found.results[1], found.total)}% · Black wins {pct(found.results[2], found.total)}%</span></div>
              <ul class="rows">
                {#each found.rows as r}
                  <li><button class="leak" onclick={() => openGame(r.id, r.ply)} style="grid-template-columns:1fr auto">
                    <span><b>{r.white}</b> <small>{r.white_elo || ""}</small> – <b>{r.black}</b> <small>{r.black_elo || ""}</small><br /><small>{r.result} · {r.year || "?"} · {r.event}</small></span>
                    <span class="num">Read →</span>
                  </button></li>
                {/each}
              </ul>
              <div class="hx">
                <button class="btn sm" disabled={page === 0 || searching} onclick={() => run(page - 1)}>Previous</button>
                <span class="small">page {page + 1} of {Math.max(1, Math.ceil(found.total / 50))} · strongest first</span>
                <button class="btn sm" disabled={(page + 1) * 50 >= found.total || searching} onclick={() => run(page + 1)}>Next</button>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    </section>
  </div></div>
</div>

{#if setup}<SetupDialog fen={pos.fen} onclose={() => (setup = false)} onuse={(f) => { setup = false; startFen = f; full = []; ply = 0; }} />{/if}
