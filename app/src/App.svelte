<script>
  import Logo from "./Logo.svelte";
  import TitleBar from "./TitleBar.svelte";
  import Explorer from "./Explorer.svelte";
  import MyGames from "./MyGames.svelte";
  import Database from "./Database.svelte";
  import Train from "./Train.svelte";
  import Settings from "./Settings.svelte";
  import Onboarding from "./Onboarding.svelte";
  import { games } from "./jobs.svelte.js";
  import { untrack } from "svelte";
  import SettingsDialog from "./SettingsDialog.svelte";
  import { invoke } from "./lib.js";
  import { ICONS } from "./icons.js";
  import { ui, nav } from "./store.svelte.js";
  import { setLang } from "./i18n.js";

  let status = $state(null);
  const check = () =>
    invoke("status").then((s) => {
      status = s;
      if (s.games === null) nav.tab = "settings";
    });
  check();
  // the download may finish after the introduction is closed
  $effect(() => {
    if (games.done) untrack(check);
  });
  $effect(() => setLang(ui.lang));
  // lets tools/strings.mjs look at the page in another language
  if (import.meta.env.DEV) window.__setLang = (l) => (ui.lang = l);

  const NAV = [["explorer", "Explorer"], ["database", "Database"], ["games", "My games"], ["train", "Train"], ["settings", "Settings"]];
  function key(e) {
    if (e.key === "[" && !e.target.matches("input,textarea") && !e.ctrlKey && !e.altKey && !e.metaKey) ui.mini = !ui.mini;
  }
</script>

<svelte:window onkeydown={key} />
<a class="skip" href="#main">Skip to content</a>
<TitleBar />
<div class="shell" class:mini={ui.mini}>
  <!-- on the sidebar's edge, so the header keeps its room -->
  <button class="edge" aria-expanded={!ui.mini} aria-label={ui.mini ? "Expand sidebar" : "Collapse sidebar"} title="{ui.mini ? 'Expand' : 'Collapse'} sidebar ( [ )" onclick={() => (ui.mini = !ui.mini)}>
    <span aria-hidden="true">{ui.mini ? "»" : "«"}</span>
  </button>
  <nav class="side" aria-label="Main">
    <div class="sidehead"><div class="brand"><Logo size={40} /><span>Chess Lab</span></div></div>
    {#each NAV as [v, t]}
      <button class="navbtn" title={t} aria-current={nav.tab === v ? "page" : undefined} onclick={() => (nav.tab = v)}>
        <span class="ic" aria-hidden="true">{@html ICONS[v]}</span><span class="lbl">{t}</span>
      </button>
    {/each}
  </nav>
  <main class="work" id="main" tabindex="-1">
    <!-- screens stay mounted so their results survive a change of screen -->
    <section hidden={nav.tab !== "explorer"}>{#if status?.games != null}<Explorer active={nav.tab === "explorer"} />{/if}</section>
    <section hidden={nav.tab !== "games"}><MyGames active={nav.tab === "games"} /></section>
    <section hidden={nav.tab !== "database"}><Database active={nav.tab === "database"} /></section>
    <section hidden={nav.tab !== "train"}><Train active={nav.tab === "train"} /></section>
    <section hidden={nav.tab !== "settings"}><Settings {status} onchange={check} /></section>
  </main>
  {#if !ui.onboarded}<Onboarding {status} onchange={check} onclose={() => (ui.onboarded = true)} />{/if}
  {#if nav.settings}<SettingsDialog onclose={() => (nav.settings = false)} />{/if}
</div>
