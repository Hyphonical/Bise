<script lang="ts">
  import { api } from './lib/api';
  import { connectEvents } from './lib/sse';
  import { store } from './lib/store.svelte';
  import Backdrop from './lib/Backdrop.svelte';
  import SearchBar from './lib/elements/SearchBar.svelte';
  import AdvancedSearch from './lib/elements/AdvancedSearch.svelte';
  import IndexWindow from './lib/elements/IndexWindow.svelte';
  import ClusterWindow from './lib/elements/ClusterWindow.svelte';
  import Button from './lib/elements/Button.svelte';
  import ResultCard from './lib/elements/ResultCard.svelte';
  import Window from './lib/elements/Window.svelte';
  import ScoreBar from './lib/elements/ScoreBar.svelte';
  import StatusDot from './lib/elements/StatusDot.svelte';
  import { fileName, fileUrl } from './lib/media';
  import type { AttachedImage, SearchHit } from './lib/types';
  import { locationLabel } from './lib/types';

  const DEFAULT_LIMIT = 10;

  let query: string = $state('');
  let attached: AttachedImage[] = $state([]);
  let weight: number = $state(0.5);
  let limit: number = $state(DEFAULT_LIMIT);
  let negative: string = $state('');
  let negativeWeight: number = $state(0.5);
  let mediaType: string = $state('all');
  let advancedOpen: boolean = $state(false);
  let loading: boolean = $state(false);
  let indexing: boolean = $state(false);
  let indexOpen: boolean = $state(false);
  let clusterOpen: boolean = $state(false);
  let minClusterSize: number | undefined = $state(5);
  let minSamples: number | undefined = $state(5);
  let indexError: string | null = $state(null);
  let indexNotice: string | null = $state(null);
  let indexCounts: string | null = $state(null);
  let selected: SearchHit | null = $state(null);
  let searched: boolean = $state(false);
  let copied: boolean = $state(false);
  let theme: string = $state(document.documentElement.dataset.theme === 'light' ? 'light' : 'dark');

  const idle = $derived(!searched && store.results.length === 0 && !store.searchError);
  const advancedActive = $derived(
    attached.length > 0 || negative.trim().length > 0 || limit !== DEFAULT_LIMIT ||
    weight !== 0.5 || negativeWeight !== 0.5 || mediaType !== 'all'
  );
  const statusTone = $derived(
    indexing
      ? 'yellow'
      : indexError || store.statusError
        ? 'red'
        : store.status?.ok
          ? 'green'
          : 'yellow'
  );

  function messageOf(error: unknown): string {
    return error instanceof Error ? error.message : String(error);
  }

  function toggleTheme() {
    theme = theme === 'light' ? 'dark' : 'light';
    document.documentElement.dataset.theme = theme;

    try {
      localStorage.setItem('bise-theme', theme);
    } catch {
      // Theme preference is best-effort; the in-memory value still applies.
    }
  }

  async function refreshStatus() {
    try {
      store.status = await api.status();
      store.statusError = null;
    } catch (error) {
      store.statusError = messageOf(error);
    }
  }

  async function runSearch(keepQuery: boolean = true) {
    const text = keepQuery ? query : '';
    const images = attached;

    if (!text.trim() && images.length === 0) {
      return;
    }

    loading = true;
    store.searchError = null;

    try {
      store.results = await api.search({ query: text, weight, limit, images, not: negative, negativeWeight, mediaType });
      searched = true;
    } catch (error) {
      store.results = [];
      store.searchError = messageOf(error);
    } finally {
      loading = false;
    }
  }
  function searchAdvanced(
    nextQuery: string,
    nextImage: AttachedImage[],
    nextWeight: number,
    nextLimit: number,
    nextNegative: string,
    nextNegativeWeight: number,
    nextMediaType: string
  ) {
    query = nextQuery;
    attached = nextImage;
    weight = nextWeight;
    limit = nextLimit;
    negative = nextNegative;
    negativeWeight = nextNegativeWeight;
    mediaType = nextMediaType;
    advancedOpen = false;
    void runSearch();
  }

  async function runIndex() {
    if (indexing) {
      return;
    }

    indexing = true;
    indexNotice = null;
    indexCounts = null;
    indexError = null;
    store.progress = null;

    try {
      const { counts, warning } = await api.startIndex();
      indexNotice = warning;
      indexCounts = `${counts.images} images · ${counts.videos} videos`;
      await refreshStatus();
    } catch (error) {
      indexError = messageOf(error);
    } finally {
      indexing = false;
    }
  }

  async function copyPath(path: string) {
    try {
      await navigator.clipboard.writeText(path);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      store.searchError = 'copy failed: clipboard unavailable';
    }
  }

  async function searchSimilar(hit: SearchHit) {
    try {
      const response = await fetch(fileUrl(hit.path));

      if (!response.ok) {
        throw new Error(`${response.status} ${response.statusText}`);
      }

      const blob = await response.blob();
      const file = new File([blob], fileName(hit.path), { type: blob.type || undefined });
      const previewUrl = URL.createObjectURL(file);

      for (const image of attached) {
        URL.revokeObjectURL(image.previewUrl);
      }

      attached = [{ file, name: fileName(hit.path), previewUrl, weight: 1 }];
      query = '';
      selected = null;
      await runSearch(false);
    } catch (error) {
      store.searchError = messageOf(error);
    }
  }

  function openFile(path: string) {
    window.open(fileUrl(path), '_blank', 'noopener');
  }

  $effect(() => {
    const close = connectEvents((text) => {
      store.progress = text || null;
    });

    return close;
  });

  $effect(() => {
    void refreshStatus();
  });
</script>

<Backdrop {theme} />

<main>
  <div class="toolbar">
    <div class="brand">
      <span class="wordmark">BISE</span>
      <span class="root" title={store.status?.root ?? ''}>
        {#if store.status?.root}
          {store.status.root}
        {:else}
          local semantic search
        {/if}
      </span>
    </div>
    <div class="center">
      <SearchBar bind:query hasImage={attached.length > 0} {advancedActive} {loading} modalOpen={advancedOpen || indexOpen || clusterOpen || selected !== null} onSearch={() => void runSearch()} onAdvanced={() => (advancedOpen = true)} />
    </div>
    <div class="toolbar-right">
      <Button frame onclick={() => (indexOpen = true)}>
        {#if indexing}
          INDEXING
        {:else}
          <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
            <path d="M1 6 H9 V9 H1 Z M5 1 V5 M3 3 L5 5 L7 3" stroke="currentColor" stroke-width="1.5" fill="none" />
          </svg>
          INDEX
        {/if}
      </Button>
      <Button frame onclick={() => (clusterOpen = true)}>
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M1 1H4V4H1Z M6 1H9V4H6Z M1 6H4V9H1Z M6 6H9V9H6Z" fill="none" stroke="currentColor" />
        </svg>
        CLUSTER
      </Button>
      <Button frame onclick={toggleTheme} label="Switch theme">
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
          <path d="M1 1 H9 V9 H1 Z" stroke="currentColor" stroke-width="1.5" fill="none" />
          <path d="M1 1 H5 V9 H1 Z" fill="currentColor" />
        </svg>
        {theme === 'light' ? 'DARK' : 'LIGHT'}
      </Button>
    </div>
  </div>

  <div class="divider frame" role="separator"></div>

  <p class="statusline" role="status" aria-live="polite">
    <span class="status-text">
      <StatusDot tone={statusTone} />
      <span class="status-msg">
        {#if store.progress}
          {store.progress}
        {:else if indexing}
          indexing…
        {:else if indexError}
          index: {indexError}
        {:else if store.statusError}
          status: {store.statusError}
        {:else if indexCounts}
          {indexCounts}
        {:else if store.status?.ok && typeof store.status.count === 'number'}
          ready: {store.status.count} files indexed
        {:else if store.status?.ok}
          ready
        {:else}
          starting…
        {/if}
      </span>
    </span>
  </p>

  {#if store.searchError}
    <p class="error frame" role="alert">{store.searchError}</p>
  {/if}
  {#if indexNotice}
    <p class="notice frame" role="status">{indexNotice}</p>
  {/if}

  {#if idle}
    <section class="idle">
      <h1>Local semantic search for images and video.</h1>
      <p>Describe what you remember. Add an image in advanced search to find similar frames.</p>
    </section>
  {:else if store.results.length > 0}
    <p class="count">{store.results.length} result{store.results.length === 1 ? '' : 's'}</p>
    <section class="grid" aria-label="Results">
      {#each store.results as hit (hit.path)}
        <ResultCard {hit} onclick={(picked) => (selected = picked)} />
      {/each}
    </section>
  {:else if searched && !loading && !store.searchError}
    <p class="empty"><span>No results. Try a shorter description.</span></p>
  {/if}
</main>

{#if advancedOpen}
  <AdvancedSearch {query} {attached} {weight} {limit} {negative} {negativeWeight} {mediaType} {loading} onclose={() => (advancedOpen = false)} onsearch={searchAdvanced} />
{/if}

{#if indexOpen}
  <IndexWindow
    root={store.status?.root}
    {indexing}
    progress={store.progress}
    counts={indexCounts}
    warning={indexNotice}
    error={indexError}
    onstart={() => void runIndex()}
    onclose={() => (indexOpen = false)}
  />
{/if}

{#if clusterOpen}
  <ClusterWindow
    root={store.status?.root}
    bind:minClusterSize
    bind:minSamples
    onclose={() => (clusterOpen = false)}
  />
{/if}

{#if selected}
  {@const hit = selected}
  {@const range = locationLabel(hit)}
  <Window title={fileName(hit.path)} onclose={() => (selected = null)}>
    <div class="preview">
      {#if hit.location.kind === 'video'}
        <video src={fileUrl(hit.path)} controls muted></video>
      {:else}
        <img src={fileUrl(hit.path)} alt={fileName(hit.path)} />
      {/if}
    </div>
    <div class="detail">
      <p class="path">{hit.path}</p>
      <p><span class="label">score</span> <ScoreBar score={hit.score} /></p>
      <p><span class="label">type</span> {hit.location.kind}</p>
      {#if range}
        <p><span class="label">duration</span> {range}</p>
      {/if}
      <div class="actions">
        <Button frame onclick={() => openFile(hit.path)}>OPEN</Button>
        <Button frame onclick={() => void copyPath(hit.path)}>
          {copied ? 'COPIED' : 'COPY PATH'}
        </Button>
        {#if hit.location.kind === 'image'}
          <Button frame onclick={() => void searchSimilar(hit)}>SEARCH SIMILAR</Button>
        {/if}
      </div>
    </div>
  </Window>
{/if}

<style>
  main {
    position: relative;
    z-index: 1;
    height: 100dvh;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    padding: 1.25rem 1.5rem 1.5rem;
  }
  .toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 1rem;
    padding-bottom: 0.75rem;
    flex: none;
  }
  .brand {
    display: flex;
    align-items: baseline;
    gap: 0.6rem;
    min-width: 0;
    flex: 1 1 0;
  }
  .wordmark {
    font-weight: 600;
    font-size: 0.95rem;
    color: var(--foreground);
    background: var(--background);
    outline: 3px solid var(--background);
    flex-shrink: 0;
  }
  .root {
    color: var(--cyan);
    font-size: 0.72rem;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    background: var(--background);
    outline: 3px solid var(--background);
  }
  .center {
    flex: 0 1 560px;
    display: flex;
    justify-content: center;
  }
  .toolbar-right {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    flex: 1 1 0;
    justify-content: flex-end;
  }
  .divider {
    height: 0;
    margin-bottom: 0.9rem;
    flex: none;
  }
  .statusline {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex: none;
    padding-bottom: 0.75rem;
    color: var(--cyan);
    font-size: 0.75rem;
  }
  .status-text {
    display: inline-flex;
    align-items: center;
    gap: 0.5rem;
    flex: 0 1 auto;
    min-width: 0;
    background: var(--background);
    outline: 3px solid var(--background);
  }
  .status-msg {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .error,
  .notice {
    flex: none;
    background: var(--background);
    padding: 0.5rem 0.6rem;
    margin-bottom: 0.75rem;
    font-size: 0.8rem;
  }
  .error {
    color: var(--red);
  }
  .notice {
    color: var(--foreground);
  }
  .idle {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 0.6rem;
    text-align: center;
    padding: 2rem 1rem;
  }
  .idle h1 {
    font-family: var(--font-mono);
    font-size: 1.3rem;
    font-weight: 600;
    color: var(--foreground);
    max-width: 34rem;
    background: var(--background);
    outline: 3px solid var(--background);
  }
  .idle p {
    color: var(--cyan);
    font-size: 0.82rem;
    max-width: 34rem;
    background: var(--background);
    outline: 3px solid var(--background);
  }
  .count {
    flex: none;
    color: var(--cyan);
    font-size: 0.75rem;
    padding-bottom: 0.6rem;
    width: fit-content;
    background: var(--background);
    outline: 3px solid var(--background);
  }
  .grid {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 0.85rem;
    align-content: start;
    padding: 4px;
  }
  .empty {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--cyan);
    font-size: 0.85rem;
  }
  .empty span {
    background: var(--background);
    outline: 3px solid var(--background);
    width: fit-content;
  }
  .preview {
    flex: 1 1 320px;
    min-width: 0;
  }
  .preview img,
  .preview video {
    width: 100%;
    max-height: 50dvh;
    object-fit: contain;
    background: var(--light-black);
    border: 1px solid var(--blue);
    display: block;
  }
  .detail {
    flex: 0 0 220px;
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    font-size: 0.8rem;
    min-width: 0;
  }
  .path {
    overflow-wrap: anywhere;
    color: var(--foreground);
  }
  .label {
    display: inline-block;
    min-width: 3.2rem;
    color: var(--cyan);
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 0.4rem;
  }
  @media (max-width: 760px) {
    .brand .root {
      display: none;
    }
    .center {
      flex: 1 1 auto;
    }
    .brand {
      flex: 0 0 auto;
    }
    .toolbar-right {
      flex: 0 0 auto;
    }
  }
</style>
