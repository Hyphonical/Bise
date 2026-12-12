<script lang="ts">
  let { score = 0, width = 120 }: { score?: number; width?: number } = $props();

  const clamped = $derived(Math.min(Math.max(score, -1), 1));
  const percent = $derived(Math.round(((clamped + 1) / 2) * 100));
</script>

<span class="scorebar" aria-label={`score ${clamped.toFixed(2)}`}>
  <span class="track" style:width={`${width}px`}><span class="fill" style:width={`${percent}%`}></span></span>
  <span class="value">{clamped.toFixed(2)}</span>
</span>

<style>
  .scorebar {
    display: inline-flex;
    align-items: center;
    gap: 0.45rem;
    font-size: 0.75rem;
  }
  .track {
    display: inline-block;
    height: 8px;
    border: 1px solid var(--blue);
    background: var(--background);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--cyan);
  }
  .value {
    color: var(--foreground);
    min-width: 3ch;
  }
</style>
