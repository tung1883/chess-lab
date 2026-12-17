<script>
  import { invoke, listen } from "./lib.js";

  let { status, onchange } = $props();
  let settings = $state({ database: "", index: "" });
  let busy = $state("");
  let message = $state("");

  invoke("get_settings").then((s) => (settings = s));
  $effect(() => {
    const stop = listen("progress", ({ payload: [stage, done, total] }) => busy && (busy = `${stage} ${done.toLocaleString()}/${total.toLocaleString()}`));
    return () => stop.then((f) => f());
  });

  async function save() {
    try {
      await invoke("save_settings", { settings: $state.snapshot(settings) });
      message = "Saved.";
      onchange();
    } catch (e) {
      message = String(e);
    }
  }
  async function download() {
    busy = "Downloading…";
    try {
      message = await invoke("download_engine");
    } catch (e) {
      message = String(e);
    }
    busy = "";
    onchange();
  }
  async function build() {
    await save();
    busy = "Starting…";
    message = "";
    try {
      message = await invoke("build_index");
    } catch (e) {
      message = String(e);
    }
    busy = "";
    onchange();
  }
</script>

<div class="panel">
  <label class="wide">ChessBase database (.cbh)<input bind:value={settings.database} /></label>
  <label class="wide">Index folder (about 9 GB for Mega 2024)<input bind:value={settings.index} /></label>
  <div class="row">
    <button onclick={save} disabled={!!busy}>Save</button>
    <button class="on" onclick={build} disabled={!!busy}>{busy || "Build index"}</button>
    <span>{message}</span>
  </div>
  <div class="small">An interrupted build continues where it stopped.</div>
</div>
<div class="panel">
  <div>Indexed games: {status?.games?.toLocaleString() ?? "none"}</div>
  {#if status?.problem}<div class="error">{status.problem}</div>{/if}
  <div>Stockfish: {status?.engine ?? "not found"}</div>
  {#if status && !status.engine}
    <div class="row"><button class="on" onclick={download} disabled={!!busy}>{busy || "Download Stockfish"}</button><span class="small">From the official releases on GitHub.</span></div>
  {/if}
</div>
