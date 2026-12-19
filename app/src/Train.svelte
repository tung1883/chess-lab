<script>
  import Board from "./Board.svelte";
  import Seg from "./ui/Seg.svelte";
  import Select from "./ui/Select.svelte";
  import { invoke, listen } from "./lib.js";
  import { nav } from "./store.svelte.js";
  import { sb } from "./sb.js";
  import { TOOLS } from "./icons.js";
  import Lichess from "./Lichess.svelte";

  let { active = true } = $props();

  const file = "abcdefgh";
  const sqName = (q) => file[q % 8] + (Math.floor(q / 8) + 1);
  const sqNum = (n) => file.indexOf(n[0]) + 8 * (+n[1] - 1);
  const toUci = (m) => sqName(m.from) + sqName(m.to) + (m.promotion ?? "");
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

  let p = $state(null); // the puzzle
  let pos = $state(null); // the board: { fen, last, legal }
  let status = $state("loading"); // loading | play | wrong | solved | shown | empty
  let tries = $state(0);
  let hint = $state(false);
  let session = $state([]); // "ok" | "retry" | "skip" for each puzzle this visit
  let counts = $state({ ready: 0, solved: 0, games: 0, index: false });
  let source = $state("db");
  let mode = $state("fast");
  let howMany = $state(200);
  let flipped = $state(false);
  let mining = $state(false);
  let found = $state(0);
  let target = $state(0);
  let note = $state("");
  let error = $state("");
  // where the puzzles come from: our own mining, or the Lichess puzzle database
  let bank = $state(localStorage.getItem("chesslab.bank") ?? "mine");
  let band = $state(localStorage.getItem("chesslab.band") ?? "1200-1600");
  let topic = $state(localStorage.getItem("chesslab.topic") ?? "");
  let lichessCount = $state(null);
  let fetching = $state("");
  const BANDS = [["0-1200", "Under 1200"], ["1200-1600", "1200 – 1600"], ["1600-2000", "1600 – 2000"], ["2000-2400", "2000 – 2400"], ["2400-4000", "2400 and over"], ["0-4000", "Any rating"]];
  const TOPICS = ["", "fork", "pin", "skewer", "discoveredAttack", "doubleCheck", "deflection", "attraction", "clearance", "interference", "intermezzo", "sacrifice", "trappedPiece", "hangingPiece", "backRankMate", "smotheredMate", "mateIn1", "mateIn2", "mateIn3", "quietMove", "defensiveMove", "kingsideAttack", "advancedPawn", "promotion", "opening", "middlegame", "endgame", "rookEndgame", "pawnEndgame"];
  const spaced = (t) => (t ? t.replace(/([a-z])([A-Z0-9])/g, "$1 $2").replace(/^./, (c) => c.toUpperCase()).replace(/ (?=[A-Z][a-z])/g, " ") : "Any theme");
  const ask = (exclude) =>
    invoke("puzzle_next", bank === "lichess" ? { theme: topic || null, exclude, lichess: band.split("-").map(Number) } : { theme: null, exclude });
  invoke("lichess_puzzle_count").then((n) => (lichessCount = n), () => (lichessCount = 0));
  function choose() {
    localStorage.setItem("chesslab.bank", bank);
    localStorage.setItem("chesslab.band", band);
    localStorage.setItem("chesslab.topic", topic);
    seen = [];
    next();
  }
  async function fetchLichess() {
    fetching = "Starting the download…";
    error = "";
    const stop = await listen("progress", ({ payload: [stage, done, total] }) => stage === "Lichess puzzles" && (fetching = done < total ? `Downloading ${done} of ${total} MB` : "Sorting the puzzles…"));
    try {
      lichessCount = await invoke("lichess_puzzle_download");
      bank = "lichess";
      choose();
    } catch (e) {
      error = String(e);
    }
    stop();
    fetching = "";
  }
  let seen = [];
  let started = false;
  let lastRefresh = 0;

  const refresh = () => invoke("puzzle_counts").then((c) => (counts = c)).catch((e) => (error = String(e)));

  let k = $state(0); // how far along the solution we are
  let turnNo = 0;
  // the opponent's last move is played out first, so it is clear whose turn it is and why
  async function lead() {
    const mine = ++turnNo;
    status = "lead";
    if (p.prev_fen) {
      pos = await invoke("play_uci", { fen: p.prev_fen, ucis: [] });
      await sleep(500);
      if (mine !== turnNo) return;
      pos = await invoke("play_uci", { fen: p.prev_fen, ucis: [p.prev] });
    } else pos = await invoke("play_uci", { fen: p.fen, ucis: [] });
    if (mine === turnNo) status = "play";
  }
  async function replay() {
    k = 0;
    hint = false;
    await lead();
  }

  async function next() {
    hint = false;
    tries = 0;
    k = 0;
    try {
      let n = await ask(seen.slice(-40));
      if (!n && seen.length) {
        seen = []; // every puzzle has been shown once: start again
        n = await ask([]);
      }
      if (!n) {
        p = null;
        pos = null;
        status = "empty";
        return;
      }
      p = n;
      seen.push(n.id);
      await lead();
    } catch (e) {
      error = String(e);
      status = "empty";
    }
  }

  $effect(() => {
    if (active && !started) {
      started = true;
      refresh().then(next);
    } else if (active) refresh();
  });
  $effect(() => {
    const stop = listen("progress", ({ payload: [stage, done, total] }) => {
      if (stage !== "Mining puzzles") return;
      found = done;
      target = total;
      if (done - lastRefresh >= 10 || done === total) {
        lastRefresh = done;
        refresh().then(() => status === "empty" && counts.ready > 0 && next());
      }
    });
    return () => stop.then((f) => f());
  });

  const after = (n) => invoke("play_uci", { fen: p.fen, ucis: p.solution.slice(0, n) });
  async function move(m) {
    if (status !== "play" && status !== "wrong") return;
    if (toUci(m) !== p.solution[k]) {
      tries++;
      status = "wrong";
      return;
    }
    const mine = turnNo;
    hint = false;
    k += 1;
    const done = k >= p.solution.length;
    status = done ? "solved" : "reply";
    if (done) {
      session = [...session, tries ? "retry" : "ok"];
      invoke("puzzle_mark", { id: p.id, solved: true, source: p.source }).then(refresh);
    }
    pos = await after(k);
    if (done) return;
    await sleep(500);
    if (mine !== turnNo) return;
    k += 1; // the opponent's reply
    pos = await after(k);
    status = "play";
  }
  const giveUp = () => {
    session = [...session, "skip"];
    invoke("puzzle_mark", { id: p.id, solved: false, source: p.source });
  };
  async function show() {
    giveUp();
    status = "shown";
    const mine = turnNo;
    for (let i = k + 1; i <= p.solution.length && mine === turnNo; i++) {
      await sleep(700);
      if (mine === turnNo) pos = await after(i);
    }
  }
  function skip() {
    giveUp();
    next();
  }

  const flip = $derived((p?.turn === "black") !== flipped);

  async function generate() {
    mining = true;
    found = 0;
    target = +howMany;
    lastRefresh = 0;
    note = "";
    error = "";
    try {
      const r = await invoke("puzzle_mine", { source, mode, count: +howMany });
      note = `${r.stopped ? "Stopped. " : ""}Added ${r.added.toLocaleString()} puzzles in ${r.secs.toFixed(0)} s, checking ${r.positions.toLocaleString()} positions.`;
    } catch (e) {
      error = String(e);
    }
    mining = false;
    await refresh();
    if (status === "empty" && counts.ready > 0) next();
  }

  // lets tools/drive_app.mjs read the puzzle on screen
  $effect(() => {
    if (import.meta.env.DEV) window.__train = { p, status, k };
  });

  const THEME = { winsMaterial: "Wins material", quietMove: "Quiet move", sacrifice: "Sacrifice", tactic: "Tactic" };
  const themeName = (t) => THEME[t] ?? (t.startsWith("mateIn") ? `Mate in ${t.slice(6)}` : spaced(t));

  const mover = $derived(p?.turn === "black" ? "Black" : "White");
  const playing = $derived(status === "play" || status === "wrong");
  const hintSquares = $derived(hint && p && playing ? [sqNum(p.solution[k].slice(0, 2))] : []);
  const marked = $derived([...hintSquares, ...(pos?.last ? [pos.last[0], pos.last[1]] : [])]);
  const yours = $derived(p ? Math.ceil(p.solution.length / 2) : 0);
  const solvedNow = $derived(session.filter((r) => r !== "skip").length);
  const line = $derived(p ? p.san.join(" ") : "");
  const canGenerate = $derived(!mining && (source === "db" ? counts.index : counts.games > 0));
</script>

<div class="head"><h1>Train<small>Tactics from {counts.ready.toLocaleString()} ready puzzles · {counts.solved.toLocaleString()} solved</small></h1></div>

<div class="ex" style="--bh: max(300px, min(calc(100vh - 34px - 150px), calc(100vw - var(--side) - 560px)))">
  <div class="boardcol">
    <div class="boardrow">
      <div class="bw">
        {#if pos}
          <Board fen={pos.fen} {flip} legal={playing ? pos.legal : null} onmove={move} highlight={marked} keyboard />
        {:else}
          <div class="panel" style="height:100%">{#if status === "loading"}Loading…{:else}No puzzles yet. Generate some with the panel on the right.{/if}</div>
        {/if}
      </div>
      <div class="boardtools" role="group" aria-label="Board tools">
        <button class="icobtn xs" aria-label="Settings" title="Settings" onclick={() => (nav.settings = true)}>{@html TOOLS.gear}</button>
        <button class="icobtn xs" aria-label="Flip board" title="Flip board" onclick={() => (flipped = !flipped)}>{@html TOOLS.flip}</button>
      </div>
    </div>
  </div>

  <div class="rightcol"><div class="rc scroll" use:sb>
    <section class="panel">
      {#if p}
        <div class="rhead"><h2>You are {mover}</h2></div>
        <div class="small" style="margin-bottom:6px">{p.prev_san ? `Your opponent played ${p.prev_san}.` : ""} {yours > 1 ? `${yours} moves to find.` : "One move to find."}</div>
        <div class="chips">
          {#each p.themes as t}<span class="chip">{themeName(t)}</span>{/each}
          {#if p.rating}<span class="chip">rated ~{p.rating}</span>{/if}
          <span class="chip">{p.source === "pgn" ? "from your games" : p.source === "lichess" ? "from Lichess" : "from the database"}</span>
        </div>
        {#if session.length}
          <div class="prog" role="img" aria-label="{solvedNow} of {session.length} solved this visit">
            {#each session.slice(-12) as r}<i class={r}></i>{/each}
          </div>
        {/if}
      {:else}
        <h2>Tactics trainer</h2>
      {/if}
      {#if p && status !== "loading" && status !== "empty"}
        <div class="fb" class:ok={status === "solved"} class:bad={status === "wrong"} aria-live="polite" style="margin-top:10px">
          {#if status === "lead"}
            Watch your opponent's move…
          {:else if status === "reply"}
            <b>Right.</b> Your opponent is replying…
          {:else if status === "play"}
            {k ? "Keep going." : "Find the best move."}{#if hint} The piece to move is marked.{/if}
          {:else if status === "wrong"}
            Not the best move. Try again, ask for a hint, or show the answer.{#if hint} The piece to move is marked.{/if}
          {:else if status === "solved"}
            <b>Correct!</b> {p.san[0]}{#if tries} · solved after a wrong try{/if}
            <br /><small>The line goes: {line}</small>
          {:else}
            The answer is <b>{p.san[k - (k % 2)] ?? p.san[0]}</b>.
            <br /><small>The line goes: {line}</small>
          {/if}
        </div>
      {/if}
      {#if p}
        <div class="hx" style="margin-top:10px">
          {#if p.prev_fen && status !== "lead" && status !== "reply"}<button class="btn sm" onclick={replay} disabled={status === "solved" || status === "shown"}>Replay last move</button>{/if}
          {#if playing}
            <button class="btn sm" onclick={() => (hint = true)}>Hint</button>
            <button class="btn sm" onclick={show}>Show answer</button>
            <button class="btn sm" onclick={skip}>Skip</button>
          {:else}
            <button class="btn pri sm" onclick={next}>Next puzzle</button>
          {/if}
        </div>
      {/if}
    </section>

    <section class="panel stack" style="gap:12px">
      <h2 style="margin:0">Puzzles from</h2>
      <Seg items={[{ value: "mine", text: "My own" }, { value: "lichess", text: "Lichess" }]} bind:value={bank} onchange={(v) => { bank = v; choose(); }} label="Puzzles from" />
      {#if bank === "lichess"}
        {#if lichessCount}
          <Select label="Rating" bind:value={band} options={BANDS.map(([value, text]) => ({ value, text }))} onchange={(v) => { band = v; choose(); }} />
          <Select label="Theme" bind:value={topic} options={TOPICS.map((t) => ({ value: t, text: spaced(t) }))} onchange={(v) => { topic = v; choose(); }} />
          <span class="small">{lichessCount.toLocaleString()} rated puzzles, stored on this computer.</span>
        {:else}
          <span class="small">The Lichess puzzle database (public domain) is one download of a few hundred MB. Afterwards it works offline.</span>
          <button class="btn pri" onclick={fetchLichess} disabled={!!fetching}>{fetching || "Download puzzles"}</button>
        {/if}
      {/if}
      <span class="error small">{error}</span>
    </section>

    {#if p && !playing}<section class="panel"><Lichess fen={pos?.fen ?? p.fen} endgame={false} /></section>{/if}

    <section class="panel stack" style="gap:12px" hidden={bank !== "mine"}>
      <h2 style="margin:0">Generate puzzles</h2>
      <Select label="Source" bind:value={source} disabled={mining} options={[{ value: "db", text: "Database (games rated 2200+)" }, { value: "mine", text: `My games (${counts.games.toLocaleString()} loaded)` }]} />
      <div class="field"><span class="lbl">Search</span><Seg items={[{ value: "fast", text: "Fast" }, { value: "thorough", text: "Thorough" }]} bind:value={mode} label="Search" /></div>
      <div class="field"><label for="how-many">How many</label><input id="how-many" class="inp" type="text" inputmode="numeric" style="max-width:140px" bind:value={howMany} disabled={mining} /></div>
      <div class="hx">
        <button class="btn pri" onclick={generate} disabled={!canGenerate}>{mining ? "Generating…" : "Generate puzzles"}</button>
        {#if mining}<button class="btn" onclick={() => invoke("puzzle_stop")}>Stop</button>{/if}
      </div>
      {#if source === "db" && !counts.index}<span class="small">Build the game index in Settings first.</span>{/if}
      {#if source === "mine" && !counts.games}<span class="small">Load your games in My games first (download them or choose a PGN file).</span>{/if}
      {#if mining}
        <span class="meter" role="progressbar" aria-label="Generating puzzles" aria-valuemin="0" aria-valuemax={target} aria-valuenow={found}><i style="width:{target ? (100 * found) / target : 0}%"></i></span>
        <span class="small">{found.toLocaleString()} of {target.toLocaleString()} found. You can keep solving meanwhile.</span>
      {/if}
      {#if note}<span class="small note">{note}</span>{/if}
      {#if error}<span class="small error">{error}</span>{/if}
      <span class="small">Each puzzle asks for at least two moves. Fast finds about 1 or 2 a second on six cores; Thorough checks deeper and is slower.</span>
    </section>
  </div></div>
</div>
