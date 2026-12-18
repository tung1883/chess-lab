<script>
  let { items, value = $bindable(), label = "" } = $props();
  function key(e) {
    const k = { ArrowRight: 1, ArrowLeft: -1 }[e.key];
    if (!k && e.key !== "Home" && e.key !== "End") return;
    e.preventDefault();
    const els = [...e.currentTarget.parentElement.children];
    const i = e.key === "Home" ? 0 : e.key === "End" ? els.length - 1 : (els.indexOf(e.currentTarget) + k + els.length) % els.length;
    els[i].focus();
    els[i].click();
  }
</script>

<div class="tabs" role="tablist" aria-label={label}>
  {#each items as o}
    <button role="tab" aria-selected={value === o.value} tabindex={value === o.value ? 0 : -1} onclick={() => (value = o.value)} onkeydown={key}>{o.text}</button>
  {/each}
</div>
