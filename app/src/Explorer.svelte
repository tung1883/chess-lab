<script>
  import Board from "./Board.svelte";
  import PlanList from "./PlanList.svelte";
  import { invoke, B, W, START, moveNo, pct } from "./lib.js";

  let { line = $bindable([]), startFen = $bindable(null), active = true } = $props();
  let view = $state("board");
  let elo = $state(2200);
  let flip = $state(false);
  let picked = $state(null);
  let pos = $state({ fen: START, legal: [], last: null, line: [] });
  let data = $state(null);
  let evalText = $state("");
  let error = $state("");
  let busy = $state(false);
  let ticket = 0;
  let groups = $state(null);
  let chosen = $state(0);
  let shownSides = $state("both");
  let groupTicket = 0;
  /** Structures are read at move 12, so they only mean something before move 10. */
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
  // only asked for while the view is open: it reads more games than the rest
  $effect(() => {
    if (view === "structures") loadGroups($state.snapshot(line), startFen, elo);
  });
  const group = $derived(groups?.groups[chosen]);
  const groupArrows = $derived(
    !group ? [] : [["white", W], ["black", B]]
      .filter(([side]) => shownSides === "both" || shownSides === side)
      .flatMap(([side, color]) => group[side].map((r) => ({ path: [r.from, r.to], color, width: 7 + r.pct / 10, op: 0.8 }))),
  );
  const listed = (routes) => routes.map((r) => `${r.text} ${r.pct}%`).join(", ") || "no piece moves this often";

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
  const sel = $derived(picked && data?.plans ? data.plans[picked.slice(0, 5)][+picked.slice(5)] : null);

  function steps(plan, color) {
    const arrows = [], nums = [];
    plan?.steps.forEach((s, i) => {
      arrows.push({ path: [s.from, s.to], color, width: 15 });
      nums.push({ sq: s.to, n: i + 1, color });
    });
    return { arrows, nums };
  }
  const drawn = $derived.by(() => {
    if (sel) return steps(sel, picked.startsWith("white") ? W : B);
    // the board view opens on each side's most common plan
    const top = view === "board" ? [steps(data?.plans?.white[0], W), steps(data?.plans?.black[0], B)] : [];
    const planned = { arrows: top.flatMap((t) => t.arrows), nums: top.flatMap((t) => t.nums) };
    if (planned.arrows.length) return planned;
    const moves = data?.moves ?? [];
    if (view === "road")
      return {
        nums: [],
        arrows: moves.slice(0, 2)
          .filter((m, i) => i === 0 || pct(m.games, total) >= 10)
          .map((m, i) => ({ path: [m.from, m.to], color: i ? "#7b4fd6" : W, width: i ? 12 : 18 })),
      };
    return { nums: [], arrows: moves.slice(0, 3).map((m, i) => ({ path: [m.from, m.to], color: W, width: [20, 14, 9][i], op: [0.85, 0.65, 0.5][i] })) };
  });
  /** A side's board: its picked plan with step numbers, else plans A to C marked by letter. */
  function sideDrawn(side) {
    const color = side === "white" ? W : B;
    const list = data?.plans?.[side] ?? [];
    if (picked?.startsWith(side)) return steps(list[+picked.slice(5)], color);
    const arrows = [], labels = new Map();
    list.slice(0, 3).forEach((plan, i) => {
      plan.steps.forEach((step, n) => {
        arrows.push({ path: [step.from, step.to], color, width: [18, 13, 9][i], op: [0.9, 0.7, 0.55][i] });
        const label = "ABC"[i] + (plan.steps.length > 1 ? n + 1 : "");
        // plans often share a move, so one badge can carry several letters
        labels.set(step.to, [...(labels.get(step.to) ?? []), label]);
      });
    });
    return { arrows, nums: [...labels].map(([sq, all]) => ({ sq, n: all.join(" "), color })) };
  }
  const caption = $derived.by(() => {
    if (sel) return "Arrows: the plan you picked, numbered in order, over the next 12 moves.";
    if (view === "two") return "Arrows: each side's plans A to C, played at any point in the next 12 moves.";
    if (view === "board" && (data?.plans?.white.length || data?.plans?.black.length))
      return "Arrows: plan A for White (orange) and Black (blue), over the next 12 moves. Click a plan to see it alone.";
    return "Arrows: the next move. Thicker means played more often.";
  });

  const note = $derived.by(() => {
    if (!data?.moves.length) return "";
    const [a, b] = data.moves;
    const share = pct(a.games, total);
    if (share >= 85) return `${a.san} is close to automatic here (${share}%).`;
    if (b && pct(b.games, total) >= 25) return `A real fork: ${a.san} (${share}%) or ${b.san} (${pct(b.games, total)}%).`;
    return `${a.san} is the usual choice (${share}%).`;
  });

  const play = (m) => (line = [...pos.line, m.san]);
  const back = () => (line = line.slice(0, -1));
  function reset() {
    startFen = null;
    line = [];
  }
  function key(e) {
    if (!active || e.target.matches("input,textarea,select")) return;
    if (e.key === "ArrowLeft") back();
    if (e.key === "ArrowRight" && data?.moves[0] && !busy) line = [...pos.line, data.moves[0].san];
  }
</script>

<svelte:window onkeydown={key} />

{#snippet header()}
  <div class="panel">
    <div class="big">{data?.name ?? "…"}</div>
    <div class="small">{busy ? "Looking…" : `${total.toLocaleString()} games`}</div>
    <div class="row crumbs">
      <button onclick={reset}>Start</button>
      {#each pos.line as s, i}
        <button class:on={i === pos.line.length - 1} onclick={() => (line = pos.line.slice(0, i + 1))}>{moveNo(s, i)}</button>
      {/each}
    </div>
  </div>
{/snippet}

{#snippet moves()}
  <div class="panel">
    <div class="orow head"><b>Move</b><span>Played</span><span>White wins · draws · Black wins</span></div>
    <div class="scroll">
      {#each data?.moves ?? [] as m}
        <button class="orow" onclick={() => play(m)}>
          <b>{m.san}</b>
          <span class="small">{m.games / total < 0.01 ? "<1" : pct(m.games, total)}% · {m.games.toLocaleString()}</span>
          <span class="wdl">
            {#each m.results as r, i}
              <span class="c{i}" style="width:{(100 * r) / m.games}%">{(100 * r) / m.games >= 12 ? pct(r, m.games) + "%" : ""}</span>
            {/each}
          </span>
        </button>
      {:else}
        <div class="small">No games continue from here.</div>
      {/each}
    </div>
  </div>
{/snippet}

<div class="row between">
  <div class="row">
    {#each [["board", "Board"], ["two", "Two sides"], ["structures", "Structures"], ["road", "Most-travelled road"]] as [v, t]}
      <button class:on={view === v} onclick={() => { view = v; picked = null; }}>{t}</button>
    {/each}
  </div>
  <label class="small">Both players rated at least
    <select bind:value={elo}>{#each [0, 2000, 2200, 2500] as e}<option value={e}>{e || "any"}</option>{/each}</select>
  </label>
</div>

{#if error}<div class="panel error">{error}</div>{/if}

{#if view === "structures"}
  <div class="main">
    <div class="left">
      <Board fen={pos.fen} {flip} highlight={pos.last ?? []} legal={pos.legal} onmove={play} arrows={groupArrows} />
      <div class="row">
        <button onclick={back}>◀ Back</button>
        <button onclick={reset}>Start</button>
        <button class:on={flip} onclick={() => (flip = !flip)}>Flip</button>
        {#each [["both", "Both sides"], ["white", "White"], ["black", "Black"]] as [v, t]}
          <button class:on={shownSides === v} onclick={() => (shownSides = v)}>{t}</button>
        {/each}
      </div>
      <div class="small">Arrows: where pieces and pawns usually are by move 12 in the chosen structure. Thicker means more of its games.</div>
    </div>
    <div class="side">
      {@render header()}
      {#if pos.line.length === 0 && !startFen}
        <div class="panel">From the start position the games are too mixed to group. Play a first move or two.</div>
      {:else if !early}
        <div class="panel">Structures are grouped in the first 10 moves. Further on, use the plans in Board view.</div>
      {:else if !groups}
        <div class="panel small">Grouping games…</div>
      {:else if !groups.groups.length}
        <div class="panel">Too few games reach this position to group them.</div>
      {:else}
        <div class="panel">
          <b>Pawn structure at move 12</b>
          {#each groups.groups as g, i}
            <button class="plan" class:sel={i === chosen} onclick={() => (chosen = i)}>
              <span>{g.name}<small>White scores {g.white_score}% ± {g.margin} · {g.games.toLocaleString()} games sampled</small></span>
              <b>{g.pct}%</b>
            </button>
          {/each}
          <div class="small">{groups.other_pct}% of {groups.games.toLocaleString()} sampled games are in smaller structures.</div>
        </div>
        {#if group}
          <div class="panel">
            <b style="color:{W}">White usually gets to</b><div>{listed(group.white)}</div>
            <b style="color:#6fb0f0">Black usually gets to</b><div>{listed(group.black)}</div>
          </div>
        {/if}
      {/if}
    </div>
  </div>
{:else if view === "two"}
  <div class="small">{caption}</div>
  <div class="two">
    {#each ["white", "black"] as side}
      <div class="column">
        <Board fen={pos.fen} {flip} highlight={pos.last ?? []} legal={pos.legal} onmove={play} {...sideDrawn(side)} />
        {#if data?.plans}
          <PlanList title="{side === 'white' ? 'White' : 'Black'} wants" color={side === "white" ? W : "#6fb0f0"}
            plans={data.plans[side]} {side} {picked} onpick={(p) => (picked = p)} />
        {:else if data}
          <div class="panel small">Fewer than 20 games reach this position.</div>
        {/if}
      </div>
    {/each}
  </div>
  {@render header()}
{:else}
  <div class="main">
    <div class="left">
      <Board fen={pos.fen} {flip} highlight={pos.last ?? []} legal={pos.legal} onmove={play} {...drawn} />
      <div class="row">
        <button onclick={back}>◀ Back</button>
        {#if view === "road"}<button onclick={() => data?.moves[0] && play(data.moves[0])}>Next move ▶</button>{/if}
        <button onclick={reset}>Start</button>
        <button class:on={flip} onclick={() => (flip = !flip)}>Flip</button>
        <span class="big">{evalText}</span>
      </div>
      <div class="small">{caption}</div>
    </div>
    <div class="side">
      {@render header()}
      {#if view === "road" && data}<div class="panel"><div class="big">{note}</div></div>{/if}
      {@render moves()}
      {#if view === "board" && data?.plans}
        <PlanList title="White plans" color={W} plans={data.plans.white} side="white" {picked} onpick={(p) => (picked = p)} />
        <PlanList title="Black plans" color="#6fb0f0" plans={data.plans.black} side="black" {picked} onpick={(p) => (picked = p)} />
        <div class="small">Plans come from {data.plans.games.toLocaleString()} of these games, over the next 12 moves.</div>
      {:else if view === "board" && data}
        <div class="panel small">Fewer than 20 games reach this position, too few to mine plans.</div>
      {/if}
    </div>
  </div>
{/if}
