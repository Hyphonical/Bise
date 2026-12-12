<script lang="ts">
  import type { AttachedImage } from '../types';

  let {
    query = $bindable(''),
    attached = $bindable(null),
    weight = $bindable(0.5),
    loading = false,
    onSearch
  }: {
    query?: string;
    attached?: AttachedImage | null;
    weight?: number;
    loading?: boolean;
    onSearch: () => void;
  } = $props();

  const PROMPTS = [
    'sunset beach',
    'dog catching a frisbee',
    'thunderstorm over mountains',
    'childhood bedroom',
    'cat on a windowsill',
    'birthday party at night',
    'train crossing a bridge',
    'night market stalls',
    'wedding dance',
    'hikers at the summit'
  ];

  let fileInput: HTMLInputElement | null = $state(null);
  let textInput: HTMLInputElement | null = $state(null);
  let dragging: boolean = $state(false);
  let dragCount: number = 0;
  let promptIndex: number = $state(0);

  const prompt = $derived(PROMPTS[promptIndex % PROMPTS.length]);
  const hasQuery = $derived(query.trim().length > 0 || attached !== null);

  $effect(() => {
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) {
      return;
    }

    const id = setInterval(() => {
      if (document.activeElement === textInput || query.trim()) {
        return;
      }

      promptIndex += 1;
    }, 3500);

    return () => clearInterval(id);
  });

  function attach(file: File | undefined) {
    if (!file) {
      return;
    }

    if (attached?.previewUrl) {
      URL.revokeObjectURL(attached.previewUrl);
    }

    attached = { file, name: file.name, previewUrl: URL.createObjectURL(file) };
    textInput?.focus();
  }

  function clearImage() {
    if (attached?.previewUrl) {
      URL.revokeObjectURL(attached.previewUrl);
    }

    attached = null;

    if (fileInput) {
      fileInput.value = '';
    }

    textInput?.focus();
  }

  function onDrop(event: DragEvent) {
    event.preventDefault();
    dragCount = 0;
    dragging = false;
    attach(event.dataTransfer?.files[0]);
  }

  function onDragOver(event: DragEvent) {
    event.preventDefault();
    dragCount += 1;
    dragging = true;
  }

  function onDragLeave() {
    dragCount -= 1;

    if (dragCount <= 0) {
      dragCount = 0;
      dragging = false;
    }
  }

  function onPaste(event: ClipboardEvent) {
    const file = Array.from(event.clipboardData?.files ?? [])[0];

    if (file) {
      event.preventDefault();
      attach(file);
    }
  }

  $effect(() => {
    const onKeydown = (event: KeyboardEvent) => {
      const active = document.activeElement;
      const typing =
        active instanceof HTMLInputElement ||
        active instanceof HTMLTextAreaElement;

      if (event.key === '/' && !typing) {
        event.preventDefault();
        textInput?.focus();
      }
    };

    window.addEventListener('keydown', onKeydown);
    return () => window.removeEventListener('keydown', onKeydown);
  });
</script>

<svelte:window ondragover={onDragOver} ondragleave={onDragLeave} ondrop={onDrop} onpaste={onPaste} />

<form
  class="searchbar frame"
  class:dragging
  onsubmit={(event) => {
    event.preventDefault();

    if (hasQuery && !loading) {
      onSearch();
    }
  }}
>
  <input type="file" accept="image/*" hidden bind:this={fileInput} onchange={() => attach(fileInput?.files?.[0])} />
  <input
    bind:this={textInput}
    type="search"
    class="text"
    placeholder={prompt}
    aria-label="Search query"
    bind:value={query}
    onkeydown={(event) => {
      if (event.key === 'Escape') {
        query = '';

        if (attached) {
          clearImage();
        }

        textInput?.blur();
      }
    }}
  />
  {#if attached}
    <span class="chip" aria-label={`Query image ${attached.name}`}>
      <img class="chip-thumb" src={attached.previewUrl} alt="" />
      <span class="chip-name">{attached.name}</span>
      <button type="button" class="chip-close" onclick={clearImage} aria-label="Remove query image">×</button>
    </span>
  {/if}
  <button type="button" class="tool icon" onclick={() => fileInput?.click()} aria-label="Attach image">
    <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
      <path d="M1 5 H9 M5 1 V9" stroke="currentColor" stroke-width="1.5" fill="none" />
    </svg>
  </button>
  <button type="submit" class="tool primary" disabled={!hasQuery || loading} aria-label="Search">
    {#if loading}
      …
    {:else}
      <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
        <path d="M1 1 H6 V6 H1 Z M6 6 L9 9" stroke="currentColor" stroke-width="1.5" fill="none" />
      </svg>
      SEARCH
    {/if}
  </button>
  {#if attached && query.trim() && !dragging}
    <span class="weight-control">
      <label for="weight">TEXT</label>
      <input id="weight" type="range" min="0" max="1" step="0.05" bind:value={weight} aria-label="Text weight" />
      <span>{weight.toFixed(2)}</span>
    </span>
  {/if}
</form>

{#if dragging}
  <div class="drop-hint" aria-hidden="true">Release to use as image query</div>
{/if}

<style>
  .searchbar {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    width: min(560px, 100%);
    background: var(--background);
    padding: 0.25rem 0.35rem;
    box-sizing: border-box;
  }
  .searchbar.dragging {
    border-color: var(--light-cyan);
  }
  .text {
    flex: 1 1 auto;
    min-width: 0;
    background: transparent;
    border: 0;
    outline: 0;
    font-size: 0.8rem;
    padding: 0.25rem 0.35rem;
  }
  .text::placeholder {
    color: var(--cyan);
  }
  .tool {
    background: var(--light-black);
    border: 1px solid var(--blue);
    color: var(--cyan);
    font-size: 0.72rem;
    height: 22px;
    padding: 0 0.5rem;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.35rem;
    line-height: 1;
    box-sizing: border-box;
    cursor: pointer;
    flex-shrink: 0;
  }
  .tool.icon {
    width: 22px;
    height: 22px;
    padding: 0;
    display: grid;
    place-items: center;
  }
  .tool:hover:not(:disabled),
  .tool:focus-visible:not(:disabled) {
    border-color: var(--light-cyan);
    color: var(--foreground);
  }
  .tool:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .primary {
    color: var(--foreground);
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    max-width: 170px;
    border: 1px solid var(--blue);
    padding: 0.12rem 0.2rem;
    flex-shrink: 0;
  }
  .chip-thumb {
    width: 26px;
    height: 26px;
    object-fit: cover;
    display: block;
  }
  .chip-name {
    max-width: 92px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 0.72rem;
  }
  .chip-close {
    color: var(--cyan);
    font-size: 0.9rem;
    line-height: 1;
    padding: 0 0.15rem;
  }
  .weight-control {
    display: inline-flex;
    align-items: center;
    gap: 0.35rem;
    font-size: 0.68rem;
    color: var(--cyan);
    flex-shrink: 0;
  }
  .weight-control input {
    width: 90px;
  }
  .drop-hint {
    position: fixed;
    inset: 0;
    z-index: 8;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.55);
    color: var(--foreground);
    font-size: 0.9rem;
    pointer-events: none;
  }
</style>
