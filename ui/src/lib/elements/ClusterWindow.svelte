<script lang="ts">
  import Button from './Button.svelte';
  import NumberInput from './NumberInput.svelte';
  import Window from './Window.svelte';

  let { root, minClusterSize = $bindable(5), minSamples = $bindable(5), onclose }: {
    root?: string;
    minClusterSize: number | undefined;
    minSamples: number | undefined;
    onclose: () => void;
  } = $props();

  let notice = $state(false);
</script>

<Window title="CLUSTER" {onclose}>
  <form class="cluster-window" onsubmit={(event) => { event.preventDefault(); notice = true; }}>
    <section>
      <div class="label">folder</div>
      <div class="root">{root || 'Current folder'}</div>
    </section>

    <section>
      <h2>Settings</h2>
      <div class="row">
        <label for="cluster-size">minimum cluster size</label>
        <NumberInput id="cluster-size" min={2} bind:value={minClusterSize} required />
      </div>
      <div class="row">
        <label for="cluster-samples">minimum samples</label>
        <NumberInput id="cluster-samples" min={1} bind:value={minSamples} required />
      </div>
      <p class="detail">Groups indexed images; videos are not included.</p>
      {#if notice}<p class="detail" role="status">Cluster execution is not connected yet.</p>{/if}
    </section>

    <div class="actions">
      <Button type="submit" variant="dialog-primary">RUN CLUSTER</Button>
    </div>
  </form>
</Window>

<style>
  .cluster-window { width: 100%; }
  section { padding: 0.8rem 0; border-bottom: 1px dotted var(--blue); }
  section:first-child { padding-top: 0; }
  h2 { margin: 0 0 0.8rem; font-size: 0.9rem; color: var(--foreground); }
  .label, label, .detail { color: var(--cyan); }
  .root { margin-top: 0.6rem; overflow-wrap: anywhere; }
  .row { display: grid; grid-template-columns: minmax(0, 15rem) minmax(0, 1fr); align-items: center; gap: 0.8rem; margin-top: 0.65rem; }
  .detail { margin: 1rem 0 0; }
  .actions { display: flex; justify-content: flex-end; padding-top: 0.8rem; }
  @media (max-width: 480px) { .row { grid-template-columns: 1fr; gap: 0.3rem; } }
</style>
