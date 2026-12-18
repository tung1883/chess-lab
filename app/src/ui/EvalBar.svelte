<script>
  // The engine's view of the position: white fills from the bottom (from the top when the board is flipped).
  let { white = 50, label = "", flip = false, words = "" } = $props();
</script>

<div class="evcol">
  <div class="evalbar" class:flip role="img" aria-label="Engine evaluation {label}{words ? ', ' + words : ''}"><div class="ewh" style="height:{white}%"></div></div>
  <div class="evnum" aria-hidden="true">{label}</div>
</div>
