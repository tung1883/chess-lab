<script>
  // The window's own title bar, in the app's light style instead of the system's black one.
  import { getCurrentWindow } from "@tauri-apps/api/window";
  const win = getCurrentWindow();
  let maximized = $state(false);
  const sync = () => win.isMaximized().then((m) => (maximized = m)).catch(() => {});
  sync();
  $effect(() => {
    addEventListener("resize", sync);
    return () => removeEventListener("resize", sync);
  });
</script>

<div class="titlebar" data-tauri-drag-region>
  <span class="ttl" data-tauri-drag-region>Chess Lab</span>
  <div class="wc">
    <button aria-label="Minimize" title="Minimize" onclick={() => win.minimize()}>
      <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true"><path d="M2 6h8" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
    </button>
    <button aria-label={maximized ? "Restore" : "Maximize"} title={maximized ? "Restore" : "Maximize"} onclick={() => win.toggleMaximize()}>
      <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true">
        {#if maximized}<path d="M3.5 4.5h5v5h-5zM5 4.5V2.5h4.5v4.5H8.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round" />{:else}<rect x="2.5" y="2.5" width="7" height="7" rx="1" fill="none" stroke="currentColor" stroke-width="1.4" />{/if}
      </svg>
    </button>
    <button class="close" aria-label="Close" title="Close" onclick={() => win.close()}>
      <svg viewBox="0 0 12 12" width="12" height="12" aria-hidden="true"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" /></svg>
    </button>
  </div>
</div>
