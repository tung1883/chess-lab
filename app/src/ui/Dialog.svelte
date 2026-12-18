<script>
  import { onMount } from "svelte";
  import { sb } from "../sb.js";

  let { title, onclose, wide = false, children } = $props();
  let box;
  const opener = document.activeElement;
  onMount(() => {
    (box.querySelector("[data-first]") ?? box.querySelector("button, input"))?.focus();
    return () => opener?.focus?.();
  });
  function key(e) {
    if (e.key === "Escape") { e.preventDefault(); onclose(); }
    else if (e.key === "Tab") {
      const f = [...box.querySelectorAll("button, input, [tabindex='0']")].filter((x) => !x.disabled && x.tabIndex >= 0 && x.offsetParent);
      if (!f.length) return;
      const i = f.indexOf(document.activeElement);
      e.preventDefault();
      f[e.shiftKey ? (i <= 0 ? f.length - 1 : i - 1) : i === f.length - 1 ? 0 : i + 1].focus();
    }
  }
</script>

<div class="dlgwrap" role="presentation" onpointerdown={(e) => e.target === e.currentTarget && onclose()} onkeydown={key}>
  <div class="dlg" class:wide role="dialog" aria-modal="true" aria-label={title} bind:this={box} use:sb={{ inset: 12 }}>
    <div class="dlghead"><h2 style="margin:0">{title}</h2><button class="icobtn" aria-label="Close" onclick={onclose}>✕</button></div>
    {@render children()}
  </div>
</div>
