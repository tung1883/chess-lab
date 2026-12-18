<script>
  // A button and drop zone for choosing a file, so the system's file control never shows.
  let { onload, accept = ".pgn", hint = "or drop a .pgn file here", button = "Choose PGN file…" } = $props();
  let input, over = $state(false), name = $state("");
  async function take(file) {
    if (!file) return;
    name = file.name;
    onload(await file.text(), file.name);
  }
</script>

<div class="drop" class:over role="group" aria-label="PGN file"
  ondragover={(e) => { e.preventDefault(); over = true; }} ondragleave={() => (over = false)}
  ondrop={(e) => { e.preventDefault(); over = false; take(e.dataTransfer.files[0]); }}>
  <button class="btn" onclick={() => input.click()}>{button}</button>
  <span class:mute={!name}>{name || hint}</span>
  <input bind:this={input} type="file" {accept} tabindex="-1" aria-hidden="true" onchange={(e) => take(e.target.files[0])} />
</div>
