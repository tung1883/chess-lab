<script>
  let { title, color, plans, side, picked, onpick } = $props();
</script>

<div class="panel">
  <b style="color:{color}">{title}</b>
  {#each plans as p, i}
    <button class="plan" class:sel={picked === side + i} onclick={() => onpick(picked === side + i ? null : side + i)}>
      <i style="background:{color}">{"ABCDEF"[i]}</i>
      <span>{p.steps.map((s) => s.text).join(" → ")}<small>done by move {p.done_by} · White score {p.white_score}%</small></span>
      <b>{p.pct}%</b>
    </button>
  {:else}
    <div class="small">No plan appears in 10% of games.</div>
  {/each}
</div>
