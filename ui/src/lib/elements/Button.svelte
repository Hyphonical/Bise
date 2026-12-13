<script lang="ts">
  import type { Snippet } from 'svelte';

  let {
    children,
    onclick,
    onkeydown,
    role,
    expanded,
    controls,
    selected,
    tabindex,
    id,
    label,
    title,
    type = 'button',
    disabled = false,
    variant = 'action',
    frame = false,
    active = false,
    element = $bindable(null)
  }: {
    children?: Snippet;
    onclick?: (event: MouseEvent) => void;
    onkeydown?: (event: KeyboardEvent) => void;
    role?: string;
    expanded?: boolean;
    controls?: string;
    selected?: boolean;
    tabindex?: number;
    id?: string;
    label?: string;
    title?: string;
    type?: 'button' | 'submit' | 'reset';
    disabled?: boolean;
    variant?: 'action' | 'primary' | 'square' | 'dialog' | 'dialog-primary' | 'bracket' | 'reset' | 'remove' | 'scrim' | 'card' | 'select' | 'option' | 'step';
    frame?: boolean;
    active?: boolean;
    element?: HTMLButtonElement | null;
  } = $props();
</script>

<button {id} {type} {onclick} {onkeydown} {title} {disabled} {role} {tabindex} aria-label={label} aria-expanded={expanded} aria-controls={controls} aria-selected={selected} bind:this={element} class:frame class:active class={['button', variant]}>
  {@render children?.()}
</button>

<style>
  .action, .primary, .square {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 0.35rem;
    height: 22px;
    padding: 0 0.5rem;
    border: 1px solid var(--blue);
    background: var(--light-black);
    color: var(--cyan);
    font-size: 0.72rem;
    line-height: 1;
    white-space: nowrap;
    flex-shrink: 0;
  }
  .square { width: 22px; padding: 0; }
  .square.active { border-color: var(--green); color: var(--green); }
  .primary { color: var(--foreground); }
  .dialog, .dialog-primary {
    padding: 0.35rem 0.7rem;
    border: 1px solid var(--blue);
    background: var(--light-black);
    color: var(--foreground);
  }
  .dialog-primary { border-color: var(--green); color: var(--green); }
  .select, .option { width: 100%; text-align: left; color: var(--foreground); }
  .select { display: flex; align-items: center; justify-content: space-between; padding: 0.45rem 0.6rem; border: 1px solid var(--blue); background: var(--light-black); }
  .option { display: block; padding: 0.4rem 0.6rem; border: 0; background: transparent; }
  .option.active { color: var(--green); }
  .option:hover, .option:focus-visible { background: var(--light-black); }
  .step { display: grid; place-items: center; width: 100%; height: 100%; padding: 0; border: 0; background: var(--light-black); color: var(--cyan); }
  .bracket, .reset, .remove { border: 0; background: transparent; color: var(--cyan); }
  .bracket, .reset { padding: 0.45rem 0; }
  .bracket { color: var(--green); }
  .reset { margin-right: auto; }
  .remove { font-size: 1.1rem; padding: 0 0.4rem; }
  .scrim { position: fixed; inset: 0; z-index: 9; padding: 0; border: 0; background: rgba(0, 0, 0, 0.6); }
  .card { display: flex; flex-direction: column; gap: 0.5rem; padding: 0.5rem; background: var(--background); text-align: left; }
  .button:disabled { opacity: 0.45; cursor: default; }
  .action:disabled { opacity: 0.5; }
  .button:not(:disabled):hover, .button:not(:disabled):focus-visible { color: var(--foreground); }
  .action:hover:not(:disabled), .action:focus-visible, .primary:hover:not(:disabled), .primary:focus-visible,
  .square:hover:not(:disabled), .square:focus-visible, .card:hover, .card:focus-visible { border-color: var(--light-cyan); }
</style>
