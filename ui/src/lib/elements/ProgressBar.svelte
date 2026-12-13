<script lang="ts">
  let { value = null, label }: { value?: number | null; label: string } = $props();
  const percent = $derived(value === null ? null : Math.max(0, Math.min(100, value)));
</script>

{#if percent === null}
  <div class="track" role="progressbar" aria-label={label}>
    <div class="fill indeterminate"></div>
  </div>
{:else}
  <div class="track" role="progressbar" aria-label={label} aria-valuemin="0" aria-valuemax="100" aria-valuenow={percent}>
    <div class="fill" style:width={`${percent}%`}></div>
  </div>
{/if}

<style>
  .track { height: 12px; overflow: hidden; box-sizing: border-box; border: 1px solid var(--blue); background: var(--light-black); }
  .fill { height: 100%; background: var(--green); }
  .indeterminate { width: 25%; animation: progress 1.5s ease-in-out infinite alternate; }
  @keyframes progress { from { transform: translateX(0); } to { transform: translateX(300%); } }
  @media (prefers-reduced-motion: reduce) { .indeterminate { animation: none; } }
</style>
