<script>
  let { value = $bindable(), min = 0, max = 100, step = 1, label, fmt = (v) => String(v), onchange } = $props();
  const set = (v) => {
    value = Math.max(min, Math.min(max, Math.round(v * 100) / 100));
    onchange?.(value);
  };
</script>

<div class="stepper" role="group" aria-label={label}>
  <button class="icobtn sm" aria-label="Decrease {label}" onclick={() => set(value - step)}>−</button>
  <output aria-live="polite">{fmt(value)}</output>
  <button class="icobtn sm" aria-label="Increase {label}" onclick={() => set(value + step)}>+</button>
</div>
