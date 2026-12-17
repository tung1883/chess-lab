<script>
  import Explorer from "./Explorer.svelte";
  import Search from "./Search.svelte";
  import Review from "./Review.svelte";
  import Leaks from "./Leaks.svelte";
  import Settings from "./Settings.svelte";
  import { invoke } from "./lib.js";

  let tab = $state("explorer");
  let status = $state(null);
  let line = $state([]);
  let startFen = $state(null);
  let reviewText = $state("");

  const check = () => invoke("status").then((s) => {
    status = s;
    if (s.games === null) tab = "settings";
  });
  check();
  function explore(fen, sans) {
    startFen = fen;
    line = sans;
    tab = "explorer";
  }
  function review(text) {
    reviewText = text;
    tab = "review";
  }
  const TABS = [["explorer", "Explorer"], ["search", "Position search"], ["review", "Game review"], ["leaks", "My leaks"], ["settings", "Settings"]];
</script>

<header>
  <h1>Chess lab</h1>
  <nav class="row">{#each TABS as [v, t]}<button class:on={tab === v} onclick={() => (tab = v)}>{t}</button>{/each}</nav>
</header>
<!-- screens stay mounted so their results survive a change of tab -->
<main hidden={tab !== "explorer"}>{#if status?.games != null}<Explorer bind:line bind:startFen active={tab === "explorer"} />{/if}</main>
<main hidden={tab !== "search"}><Search onexplore={explore} onreview={review} /></main>
<main hidden={tab !== "review"}><Review bind:text={reviewText} active={tab === "review"} /></main>
<main hidden={tab !== "leaks"}><Leaks onexplore={explore} /></main>
<main hidden={tab !== "settings"}><Settings {status} onchange={check} /></main>
