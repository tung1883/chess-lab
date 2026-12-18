<script>
  let { checked = $bindable(false), label, onchange, children } = $props();
</script>

<button class="sw" role="switch" aria-checked={checked} onclick={() => { checked = !checked; onchange?.(checked); }}>
  <span class="knob" aria-hidden="true"></span>{label}{@render children?.()}
</button>
