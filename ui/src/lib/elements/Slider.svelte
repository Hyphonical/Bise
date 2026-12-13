<script lang="ts">
  let { id, value = $bindable(0) }: { id: string; value: number } = $props();
</script>

<input {id} type="range" min="0" max="1" step="0.1" bind:value />

<style>
  input { flex: 1; min-width: 0; appearance: none; background: transparent; }
  input::-webkit-slider-runnable-track { height: 3px; background: var(--blue); }
  input::-webkit-slider-thumb { appearance: none; width: 10px; height: 10px; margin-top: -3.5px; background: var(--green); border: 0; border-radius: 0; }
  input::-moz-range-track { height: 3px; background: var(--blue); }
  input::-moz-range-thumb { width: 10px; height: 10px; background: var(--green); border: 0; border-radius: 0; }
</style>
