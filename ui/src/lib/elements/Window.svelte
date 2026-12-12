<script lang="ts">
  import type { Snippet } from 'svelte';

  let { title, onclose, children }: { title: string; onclose: () => void; children: Snippet } = $props();

  let closeButton: HTMLButtonElement | null = $state(null);

  $effect(() => {
    closeButton?.focus();
  });

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.stopPropagation();
      onclose();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

<button type="button" class="scrim" onclick={onclose} aria-label="Close"></button>
<div class="window frame" role="dialog" aria-modal="true" aria-label={title}>
  <div class="bar-row">
    <span class="title">{title}</span>
    <button type="button" class="close" onclick={onclose} aria-label="Close" bind:this={closeButton}>
      <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
        <path d="M1 1 L9 9 M9 1 L1 9" stroke="currentColor" stroke-width="1.5" fill="none" />
      </svg>
    </button>
  </div>
  <div class="body">
    {@render children()}
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 9;
    padding: 0;
    border: 0;
    background: rgba(0, 0, 0, 0.6);
    cursor: pointer;
  }
  .window {
    position: fixed;
    z-index: 10;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: min(720px, calc(100vw - 3rem));
    max-height: calc(100dvh - 3rem);
    overflow-y: auto;
    background: var(--background);
  }
  .bar-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.6rem;
    padding: 0.5rem 0.6rem;
    border-bottom: 1px solid var(--blue);
  }
  .title {
    font-size: 0.9rem;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .close {
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    padding: 0;
    background: var(--light-black);
    border: 1px solid var(--blue);
    color: var(--cyan);
    cursor: pointer;
    flex-shrink: 0;
  }
  .close:hover,
  .close:focus-visible {
    border-color: var(--light-cyan);
    color: var(--foreground);
  }
  .body {
    padding: 0.9rem 1rem;
    display: flex;
    gap: 1rem;
    align-items: flex-start;
  }
  @media (max-width: 640px) {
    .body {
      flex-direction: column;
    }
  }
</style>
