<script lang="ts">
  import Button from './Button.svelte';
  import TextInput from './TextInput.svelte';

  let {
    query = $bindable(''),
    hasImage = false,
    advancedActive = false,
    loading = false,
    modalOpen = false,
    onSearch,
    onAdvanced
  }: {
    query?: string;
    hasImage?: boolean;
    advancedActive?: boolean;
    loading?: boolean;
    modalOpen?: boolean;
    onSearch: () => void;
    onAdvanced: () => void;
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

  let textInput: HTMLInputElement | null = $state(null);
  let promptIndex = $state(0);

  const prompt = $derived(PROMPTS[promptIndex % PROMPTS.length]);
  const hasQuery = $derived(query.trim().length > 0 || hasImage);

  $effect(() => {
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;

    const id = setInterval(() => {
      if (document.activeElement !== textInput && !query.trim()) promptIndex += 1;
    }, 3500);

    return () => clearInterval(id);
  });

  $effect(() => {
    const onKeydown = (event: KeyboardEvent) => {
      if (modalOpen) return;
      const active = document.activeElement;
      const typing = active instanceof HTMLInputElement || active instanceof HTMLTextAreaElement;

      if (event.key === '/' && !typing) {
        event.preventDefault();
        textInput?.focus();
      }
    };

    window.addEventListener('keydown', onKeydown);
    return () => window.removeEventListener('keydown', onKeydown);
  });
</script>

<form class="searchbar frame" onsubmit={(event) => {
  event.preventDefault();
  if (hasQuery && !loading) onSearch();
}}>
  <TextInput
    variant="search"
    bind:element={textInput}
    bind:value={query}
    placeholder={prompt}
    label="Search query"
    onkeydown={(event) => {
      if (event.key === 'Escape') {
        query = '';
        textInput?.blur();
      }
    }}
  />
  <Button variant="square" active={advancedActive} onclick={onAdvanced} label={advancedActive ? 'Advanced search, settings active' : 'Advanced search'} title={advancedActive ? 'Advanced search: settings active' : 'Advanced search'}>
    <svg width="10" height="10" viewBox="22 22 20 20" aria-hidden="true">
      <path d="M22 26H42 M22 38H42" fill="none" stroke="currentColor" stroke-width="2" />
      <rect x="25" y="22.5" width="7" height="7" fill="currentColor" />
      <rect x="32" y="34.5" width="7" height="7" fill="currentColor" />
    </svg>
  </Button>
  <Button type="submit" variant="primary" disabled={!hasQuery || loading} label="Search">
    {#if loading}
      …
    {:else}
      <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
        <path d="M1 1 H6 V6 H1 Z M6 6 L9 9" stroke="currentColor" stroke-width="1.5" fill="none" />
      </svg>
      SEARCH
    {/if}
  </Button>
</form>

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
</style>
