<script>
  import Board from "./Board.svelte";
  import { invoke } from "./lib.js";
  import { openGame } from "./store.svelte.js";

  // the position to match, and the moves that should follow it
  let { fen, sans, plan } = $props();

  let found = $state(null);
  let busy = $state(false);
  let error = $state("");
  let side = $state("same");
  let ticket = 0;
  const at = $derived(`${fen} ${sans.join(" ")} | ${plan.join(" ")}`);
  $effect(() => {
    at;
    ticket++;
    found = null;
    busy = false;
  });

  async function search() {
    const mine = ++ticket;
    busy = true;
    error = "";
    try {
      const r = await invoke("similar_positions", { fen, sans: $state.snapshot(sans), plan: $state.snapshot(plan) });
      if (mine !== ticket) return;
      found = r;
    } catch (e) {
      error = String(e);
    }
    if (mine === ticket) busy = false;
  }
  const mine = $derived(plan.filter((_, i) => i % 2 === 0));
</script>

<div class="stack" style="gap:10px">
  <div class="small">
    {#if mine.length}Looking for this pawn structure followed by <b translate="no">{mine.join(", ")}</b>.
    {:else}Looking for this pawn structure. To search for a plan too, play its moves and then step back to here.{/if}
  </div>
  <div class="hx"><button class="btn pri" onclick={search} disabled={busy}>{busy ? "Searching…" : "Find similar"}</button></div>
  {#if error}<div class="error">{error}</div>{/if}
  {#if found}
    <div class="seg" role="radiogroup" aria-label="Which matches">
      {#each [["same", "Same side"], ["other", "Mirrored or colours reversed"]] as [v, t]}
        <button role="radio" aria-checked={side === v} onclick={() => (side = v)}>{t}</button>
      {/each}
    </div>
    <div class="small">Best matches among games with both players 2400+.{#if found.isolated} Each keeps the isolated centre pawn.{/if}</div>
    {#each found[side] as h}
      <button class="simcard" onclick={() => openGame(h.id, h.ply)}>
        <span class="simboard"><Board fen={h.fen} flip={h.fen.split(" ")[1] === "b"} arrows={h.arrows.map(([a, b]) => ({ path: [a, b], color: "#8e44ad" }))} /></span>
        <span translate="no"><b>{h.white}</b> – <b>{h.black}</b>, {h.year || "?"}<br />
          <small>{h.diff ? `${h.diff} pawn squares differ` : "same pawns"}{h.reversed ? " · colours reversed" : ""}{h.mirrored ? " · other wing" : ""}</small><br />
          <small>{h.line}</small></span>
      </button>
    {:else}<div class="small">Nothing close enough was found.</div>{/each}
  {/if}
</div>
