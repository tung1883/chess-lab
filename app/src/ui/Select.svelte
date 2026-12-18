<script>
  // A listbox that looks like the rest of the app instead of the system's drop-down.
  // `chunky` is the compact button form for toolbars: the label sits inside it
  let { options, value = $bindable(), label = "", disabled = false, chunky = false, onchange } = $props();
  const uid = "sel" + Math.random().toString(36).slice(2, 8);
  const opts = $derived(options.map((o) => (typeof o === "object" ? o : { value: o, text: String(o) })));
  const cur = $derived(opts.find((o) => o.value === value)?.text ?? "");
  let open = $state(false);
  let root = $state(), btn = $state(), list = $state();

  function toggle(on = !open) {
    open = on;
    if (on) queueMicrotask(() => (list?.querySelector("[aria-selected=true]") ?? list?.firstElementChild)?.focus());
    else btn?.focus();
  }
  function pick(o) {
    value = o.value;
    open = false;
    btn?.focus();
    onchange?.(o.value);
  }
  function key(e, o) {
    const li = e.currentTarget;
    if (e.key === "ArrowDown") { e.preventDefault(); (li.nextElementSibling ?? li).focus(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); (li.previousElementSibling ?? li).focus(); }
    else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); pick(o); }
    else if (e.key === "Escape" || e.key === "Tab") { e.preventDefault(); toggle(false); }
  }
</script>

<svelte:window onpointerdown={(e) => open && !root?.contains(e.target) && (open = false)} />

<div class={chunky ? "" : "field"}>
  {#if label && !chunky}<span class="lbl" id="{uid}-l">{label}</span>{/if}
  <div class="sel" class:chunky bind:this={root}>
    <button class="selbtn" class:chunky bind:this={btn} {disabled} aria-haspopup="listbox" aria-expanded={open} aria-labelledby="{label ? uid + '-l ' : ''}{uid}-v"
      onclick={() => toggle()} onkeydown={(e) => (e.key === "ArrowDown" || e.key === "ArrowUp") && (e.preventDefault(), toggle(true))}>
      {#if chunky && label}<span class="lbl2" id="{uid}-l">{label}</span>{/if}<span id="{uid}-v">{cur}</span>
    </button>
    {#if open}
      <ul role="listbox" bind:this={list} aria-label={label || undefined}>
        {#each opts as o}
          <li role="option" tabindex="-1" aria-selected={o.value === value} onclick={() => pick(o)} onkeydown={(e) => key(e, o)}>{o.text}</li>
        {/each}
      </ul>
    {/if}
  </div>
</div>
