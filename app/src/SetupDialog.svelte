<script>
  import Dialog from "./ui/Dialog.svelte";
  import Seg from "./ui/Seg.svelte";
  import Board from "./Board.svelte";
  import PIECES from "./pieces.js";
  import { invoke, pieces, placement } from "./lib.js";

  let { fen, onuse, onclose } = $props();
  // the editor starts from the position it was opened with and then lives on its own
  /* svelte-ignore state_referenced_locally */
  let board = $state(pieces(fen));
  let turn = $state(fen.split(" ")[1] ?? "w");
  let brush = $state("P");
  let text = $state(fen);
  let error = $state("");

  function paint(q) {
    const next = { ...board };
    if (brush && next[q] !== brush) next[q] = brush;
    else delete next[q];
    board = next;
  }
  /** Castling rights follow from kings and rooks standing at home. */
  function castling() {
    const has = (q, p) => board[q] === p;
    return ((has(4, "K") && has(7, "R") ? "K" : "") + (has(4, "K") && has(0, "R") ? "Q" : "") + (has(60, "k") && has(63, "r") ? "k" : "") + (has(60, "k") && has(56, "r") ? "q" : "")) || "-";
  }
  async function use(f) {
    try {
      await invoke("position", { fen: f, sans: [] }); // checks that it is a real position
      onuse(f);
    } catch (e) {
      error = String(e);
    }
  }
</script>

<Dialog title="Set up a position" {onclose} wide>
  <div class="stack">
    <div class="form" style="grid-template-columns:1fr auto">
      <div class="field"><label for="fen-in">FEN</label><input id="fen-in" class="inp" bind:value={text} data-first /></div>
      <button class="btn" onclick={() => use(text)}>Load FEN</button>
    </div>
    <div style="display:flex;gap:20px;flex-wrap:wrap;align-items:flex-start">
      <div style="width:min(400px,100%);aspect-ratio:1;position:relative"><Board fen={`${placement(board)} ${turn} - - 0 1`} onsquare={paint} /></div>
      <div class="stack" style="flex:1;min-width:240px">
        <div class="lbl">Pick a piece, then click squares to place it. Click a placed piece again to remove it.</div>
        <div class="hx" role="radiogroup" aria-label="Piece to place">
          {#each "KQRBNPkqrbnp" as p}
            <button class="icobtn" role="radio" aria-checked={brush === p} aria-label={p} style={brush === p ? "background:var(--blue-bg);border-color:var(--blue-edge)" : ""} onclick={() => (brush = p)}>
              <svg viewBox="0 0 45 45" width="30" height="30" aria-hidden="true">{@html PIECES[p]}</svg>
            </button>
          {/each}
          <button class="btn sm" aria-pressed={brush === ""} onclick={() => (brush = "")}>Erase</button>
        </div>
        <div class="hx"><button class="btn sm" onclick={() => (board = {})}>Clear board</button>
          <Seg items={[{ value: "w", text: "White to move" }, { value: "b", text: "Black to move" }]} bind:value={turn} label="Side to move" /></div>
        {#if error}<div class="error">{error}</div>{/if}
      </div>
    </div>
  </div>
  <div class="dlgfoot"><button class="btn" onclick={onclose}>Cancel</button><button class="btn pri" onclick={() => use(`${placement(board)} ${turn} ${castling()} - 0 1`)}>Use this position</button></div>
</Dialog>
