<script lang="ts">
  import Button from './Button.svelte';

  let { id, label, options, value = $bindable('') }: {
    id: string;
    label: string;
    options: { value: string; label: string }[];
    value: string;
  } = $props();

  let open = $state(false);
  let highlighted = $state(0);
  let container: HTMLDivElement;
  let trigger: HTMLButtonElement | null = $state(null);
  const selectedLabel = $derived(options.find((option) => option.value === value)?.label ?? '');

  function show() {
    highlighted = Math.max(0, options.findIndex((option) => option.value === value));
    open = true;
  }

  function choose(index: number) {
    const option = options[index];
    if (!option) return;
    value = option.value;
    open = false;
    trigger?.focus();
  }

  function onKeydown(event: KeyboardEvent) {
    if (event.key === 'Escape' && open) {
      event.preventDefault();
      event.stopPropagation();
      open = false;
      trigger?.focus();
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (!open) {
        show();
      } else {
        const direction = event.key === 'ArrowDown' ? 1 : -1;
        highlighted = (highlighted + direction + options.length) % options.length;
      }
    } else if (open && (event.key === 'Enter' || event.key === ' ')) {
      event.preventDefault();
      choose(highlighted);
    } else if (event.key === 'Tab') {
      open = false;
    }
  }

  function onPointerDown(event: PointerEvent) {
    if (open && event.target instanceof Node && !container.contains(event.target)) open = false;
  }
</script>

<svelte:window onpointerdown={onPointerDown} />

<div class="dropdown" bind:this={container}>
  <Button variant="select" {id} {label} expanded={open} controls={`${id}-options`} onkeydown={onKeydown} onclick={() => open ? (open = false) : show()} bind:element={trigger}>
    <span>{selectedLabel}</span>
    <svg width="10" height="6" viewBox="0 0 10 6" aria-hidden="true"><path d="M1 1L5 5L9 1" fill="none" stroke="currentColor" /></svg>
  </Button>
  {#if open}
    <div id={`${id}-options`} class="options" role="listbox" aria-label={label}>
      {#each options as option, index (option.value)}
        <Button variant="option" role="option" selected={option.value === value} active={index === highlighted} tabindex={-1} onclick={() => choose(index)}>
          {option.value === value ? '■' : ' '} {option.label}
        </Button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .dropdown { position: relative; width: min(190px, 100%); }
  .options { position: absolute; z-index: 1; top: 100%; left: 0; width: 100%; box-sizing: border-box; border: 1px solid var(--blue); background: var(--background); }
</style>
