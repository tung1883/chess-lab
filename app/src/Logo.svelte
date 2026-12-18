<script>
  let { size = 40 } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 64 64" role="img" aria-label="Chess lab">
  <clipPath id="logoclip"><rect width="64" height="64" rx="10" /></clipPath>
  <g clip-path="url(#logoclip)">
    <rect width="64" height="64" fill="var(--sq1)" />
    {#each Array(16) as _, i}
      {#if ((i % 4) + Math.floor(i / 4)) % 2}<rect x={(i % 4) * 16} y={Math.floor(i / 4) * 16} width="16" height="16" fill="var(--sq2)" />{/if}
    {/each}
  </g>
</svg>
