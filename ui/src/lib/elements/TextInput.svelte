<script lang="ts">
  let {
    id,
    value = $bindable(''),
    variant = 'field',
    placeholder,
    label,
    onkeydown,
    element = $bindable(null)
  }: {
    id?: string;
    value: string;
    variant?: 'field' | 'search';
    placeholder?: string;
    label?: string;
    onkeydown?: (event: KeyboardEvent) => void;
    element?: HTMLInputElement | null;
  } = $props();
</script>

{#if variant === 'search'}
  <input {id} type="search" class="search" {placeholder} aria-label={label} {onkeydown} bind:this={element} bind:value />
{:else}
  <input {id} type="text" class="input-field field" {placeholder} aria-label={label} {onkeydown} bind:this={element} bind:value />
{/if}

<style>
  input { min-width: 0; color: var(--foreground); background: transparent; font: inherit; }
  .field { width: 100%; }
  .search { flex: 1 1 auto; border: 0; outline: 0; font-size: 0.8rem; padding: 0.25rem 0.35rem; }
  .search::placeholder { color: var(--cyan); }
</style>
