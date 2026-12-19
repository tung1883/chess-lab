<script>
  import { invoke } from "./lib.js";

  // "open in Lichess" and, with few enough pieces, the tablebase's answer
  let { fen, endgame = true } = $props();

  let verdict = $state(null);
  let busy = $state(false);
  let error = $state("");
  const pieces = $derived(fen.split(" ")[0].replace(/[^a-z]/gi, "").length);
  $effect(() => {
    fen;
    verdict = null;
    error = "";
  });

  const open = () => invoke("open_lichess", { url: `https://lichess.org/analysis/standard/${fen.replaceAll(" ", "_")}` }).catch((e) => (error = String(e)));
  async function ask() {
    const at = fen;
    busy = true;
    error = "";
    try {
      const found = await invoke("tablebase", { fen: at });
      if (at === fen) verdict = found;
    } catch (e) {
      error = String(e);
    }
    busy = false;
  }
  const WORDS = { win: "wins", loss: "loses", draw: "draws", "cursed-win": "wins, but not within fifty moves", "blessed-loss": "loses, but holds by the fifty-move rule" };
  const side = $derived(fen.split(" ")[1] === "b" ? "Black" : "White");
</script>

<div class="hx">
  <button class="btn sm" onclick={open} title="Sends this position to Lichess, in your browser">Open in Lichess</button>
  {#if endgame && pieces <= 7}<button class="btn sm" onclick={ask} disabled={busy} title="Sends this position to the Lichess tablebase">{busy ? "Asking…" : "Endgame answer"}</button>{/if}
</div>
{#if error}<div class="small error">{error}</div>{/if}
{#if verdict}
  <div class="fb" style="margin-top:8px" aria-live="polite">
    <b>{side} to move {WORDS[verdict.category] ?? verdict.category}.</b>
    <div class="small" translate="no">{verdict.moves.slice(0, 8).map(([san, result]) => `${san} ${WORDS[result] ?? result}`).join(" · ")}</div>
  </div>
{/if}
