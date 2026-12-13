<script lang="ts">
  import Button from './Button.svelte';
  import ProgressBar from './ProgressBar.svelte';
  import StatusDot from './StatusDot.svelte';
  import Window from './Window.svelte';

  let { root, indexing, progress, counts, warning, error, onstart, onclose }: {
    root?: string;
    indexing: boolean;
    progress: string | null;
    counts: string | null;
    warning: string | null;
    error: string | null;
    onstart: () => void;
    onclose: () => void;
  } = $props();

  const position = $derived.by(() => {
    const current = progress?.match(/^indexing (\d+) of (\d+)$/);
    if (current) return { current: Number(current[1]), total: Number(current[2]) };

    const initial = progress?.match(/^indexing (\d+) files$/);
    return initial ? { current: 0, total: Number(initial[1]) } : null;
  });
  const percent = $derived(position && position.total > 0 ? position.current / position.total * 100 : null);
</script>

<Window title="INDEX" {onclose}>
  <div class="index-window">
    <section>
      <div class="label">folder</div>
      <div class="root">{root || 'Current folder'}</div>
    </section>

    <section aria-live="polite">
      {#if indexing}
        <div class="progress-heading">
          <span class="label">indexing</span>
          {#if position && position.total > 0}<span>{position.current} / {position.total}</span>{/if}
        </div>
        <ProgressBar value={percent} label="Indexing progress" />
        <div class="detail">
          {#if position && position.current > 0}
            Indexing file {position.current} of {position.total}
          {:else}
            {progress || 'Preparing index…'}
          {/if}
        </div>
      {:else if error}
        <div class="label">status</div>
        <div class="status"><StatusDot tone="red" /> Indexing failed</div>
        <div class="error" role="alert">{error}</div>
      {:else if counts !== null}
        <div class="label">status</div>
        <div class="status"><StatusDot tone="green" /> Done</div>
        <div class="detail">{counts}</div>
        {#if warning}<div class="warning">{warning}</div>{/if}
      {:else}
        <div class="label">status</div>
        <div class="status"><StatusDot tone="green" /> Ready to index</div>
        <div class="detail">Existing index will be updated.</div>
      {/if}
    </section>

    <div class="actions">
      {#if indexing}
        <span class="detail">Closing this window won’t stop indexing.</span>
      {:else}
        <Button variant="dialog-primary" onclick={onstart}>START INDEX</Button>
      {/if}
    </div>
  </div>
</Window>

<style>
  .index-window { width: 100%; }
  section { padding: 0.8rem 0; border-bottom: 1px dotted var(--blue); }
  section:first-child { padding-top: 0; }
  .label, .detail { color: var(--cyan); }
  .root { margin-top: 0.6rem; overflow-wrap: anywhere; }
  .status { display: flex; align-items: center; gap: 0.6rem; margin-top: 0.8rem; }
  .progress-heading { display: flex; justify-content: space-between; gap: 1rem; margin-bottom: 0.7rem; }
  .detail, .error, .warning { margin-top: 0.8rem; overflow-wrap: anywhere; }
  .error { color: var(--red); }
  .warning { color: var(--yellow); }
  .actions { display: flex; justify-content: flex-end; padding-top: 0.8rem; }
  .actions .detail { margin: 0 auto 0 0; }
</style>
