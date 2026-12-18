<script>
  import Dialog from "./ui/Dialog.svelte";
  import Switch from "./ui/Switch.svelte";
  import Seg from "./ui/Seg.svelte";
  import { FLAGS } from "./icons.js";
  import Stepper from "./ui/Stepper.svelte";
  import { roving } from "./ui/roving.js";
  import { sb } from "./sb.js";
  import PIECES from "./pieces.js";
  import { ui } from "./store.svelte.js";
  import { BOARDS, PIECESETS, nice, boardUrl, pieceUrl } from "./themes.js";

  let { onclose } = $props();
</script>

{#snippet knight(set, color)}
  {#if set === "default"}
    <svg viewBox="0 0 45 45" aria-hidden="true">{@html PIECES[color === "w" ? "N" : "n"]}</svg>
  {:else}
    <img src={pieceUrl(set, color, "n")} alt="" draggable="false" />
  {/if}
{/snippet}

<Dialog title="Settings" {onclose}>
  <h3 class="sh">Language</h3>
  <Seg items={[{ value: "en", text: "English", icon: FLAGS.en }, { value: "vi", text: "Tiếng Việt", icon: FLAGS.vi }]} bind:value={ui.lang} label="Language" />
  <h3 class="sh">Board design</h3>
  <div class="themes" role="radiogroup" aria-label="Board design" use:sb={{ inset: 10 }}>
    {#each ["default", ...BOARDS] as id}
      <button class="theme" role="radio" aria-checked={ui.theme === id} tabindex={ui.theme === id ? 0 : -1} data-first={ui.theme === id ? "" : undefined} onclick={() => (ui.theme = id)} onkeydown={roving}>
        <span class="thumb" aria-hidden="true">
          {#if id === "default"}<span class="sw2"><span style="background:#ebecd0"></span><span style="background:#739552"></span><span style="background:#739552"></span><span style="background:#ebecd0"></span></span>{:else}<img src={boardUrl(id)} alt="" />{/if}
        </span>
        <span translate={id === "default" ? undefined : "no"}>{nice(id)}</span>
      </button>
    {/each}
  </div>
  <h3 class="sh">Piece design</h3>
  <div class="themes" role="radiogroup" aria-label="Piece design" use:sb={{ inset: 10 }}>
    {#each ["default", ...PIECESETS] as id}
      <button class="theme" role="radio" aria-checked={ui.pieces === id} tabindex={ui.pieces === id ? 0 : -1} onclick={() => (ui.pieces = id)} onkeydown={roving}>
        <span class="pv" aria-hidden="true"><span class="pvq l">{@render knight(id, "w")}</span><span class="pvq d">{@render knight(id, "b")}</span></span>
        <span translate={id === "default" ? undefined : "no"}>{id === "default" ? "Standard" : nice(id)}</span>
      </button>
    {/each}
  </div>
  <h3 class="sh">Engine</h3>
  <div class="stack" style="gap:14px">
    <div class="field"><span class="lbl" id="depth-l">Review and leak depth</span><Stepper bind:value={ui.depth} min={10} max={30} label="review depth" /></div>
    <div><Switch bind:checked={ui.evalbar} label="Show evaluation bar" /></div>
  </div>
  <div class="dlgfoot"><button class="btn pri" onclick={onclose}>Done</button></div>
</Dialog>
