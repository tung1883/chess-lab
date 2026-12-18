<script>
  import { invoke, listen } from "./lib.js";
  import { sb } from "./sb.js";
  import Seg from "./ui/Seg.svelte";
  import { FLAGS } from "./icons.js";
  import { ui, nav } from "./store.svelte.js";

  let { status, onchange } = $props();
  let settings = $state({ database: "", index: "" });
  let busy = $state("");
  let message = $state("");

  invoke("get_settings").then((s) => (settings = s));
  $effect(() => {
    const stop = listen("progress", ({ payload: [stage, done, total] }) => busy && stage !== "Mining puzzles" && stage !== "Downloading" && (busy = `${stage} ${done.toLocaleString()}/${total.toLocaleString()}`));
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

<div class="head"><h1>Settings<small>Where your database lives, and the engine</small></h1></div>
<div class="pad" use:sb>
  <div class="stack" style="max-width:760px">
    <div class="panel stack">
      <h2>Appearance</h2>
      <div class="field"><span class="lbl">Language</span><Seg items={[{ value: "en", text: "English", icon: FLAGS.en }, { value: "vi", text: "Tiếng Việt", icon: FLAGS.vi }]} bind:value={ui.lang} label="Language" /></div>
      <div><button class="btn sm" onclick={() => (nav.settings = true)}>Board and piece design…</button></div>
    </div>
    <div class="panel stack">
      <h2>Database</h2>
      <div class="field"><label for="db-path">ChessBase database (.cbh)</label><input id="db-path" class="inp" bind:value={settings.database} /></div>
      <div class="field"><label for="ix-path">Index folder (about 9 GB for Mega 2024)</label><input id="ix-path" class="inp" bind:value={settings.index} /></div>
      <div class="hx">
        <button class="btn" onclick={save} disabled={!!busy}>Save</button>
        <button class="btn pri" onclick={build} disabled={!!busy}>{busy || "Build index"}</button>
        <span>{message}</span>
      </div>
      <span class="small">An interrupted build continues where it stopped.</span>
    </div>
    <div class="panel stack">
      <h2>Status</h2>
      <div>Indexed games: <b>{status?.games?.toLocaleString() ?? "none"}</b></div>
      {#if status?.problem}<div class="error">{status.problem}</div>{/if}
      <div>Stockfish: <b>{status?.engine ?? "not found"}</b></div>
      {#if status && !status.engine}
        <div class="hx"><button class="btn pri" onclick={download} disabled={!!busy}>{busy || "Download Stockfish"}</button><span class="small">From the official releases on GitHub.</span></div>
      {/if}
    </div>
  </div>
</div>
