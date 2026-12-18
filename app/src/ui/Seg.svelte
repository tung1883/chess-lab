<script>
  // A row of choices where exactly one is on. Arrow keys move and choose.
  let { items, value = $bindable(), label = "", onchange } = $props();
  const list = $derived(items.map((o) => (typeof o === "object" ? o : { value: o, text: String(o) })));
  function key(e) {
    const k = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!k && e.key !== "Home" && e.key !== "End") return;
    e.preventDefault();
    const els = [...e.currentTarget.parentElement.children];
    const i = e.key === "Home" ? 0 : e.key === "End" ? els.length - 1 : (els.indexOf(e.currentTarget) + k + els.length) % els.length;
    els[i].focus();
    els[i].click();
  }
</script>

<div class="seg" role="radiogroup" aria-label={label}>
  {#each list as o}
    <button role="radio" aria-checked={value === o.value} tabindex={value === o.value ? 0 : -1} onclick={() => { value = o.value; onchange?.(o.value); }} onkeydown={key}>{#if o.icon}<span class="fl" aria-hidden="true">{@html o.icon}</span>{/if}{o.text}</button>
  {/each}
</div>
