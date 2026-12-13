<script lang="ts">
  import Button from './Button.svelte';

  let { id, value = $bindable(), min, max, step = 1, required = false }: {
    id: string;
    value: number | undefined;
    min?: number;
    max?: number;
    step?: number;
    required?: boolean;
  } = $props();

  let input: HTMLInputElement;

  function change(direction: 'up' | 'down') {
    if (direction === 'up') input.stepUp();
    else input.stepDown();

    value = Number.isNaN(input.valueAsNumber) ? undefined : input.valueAsNumber;
  }
</script>

<div class="number-input">
  <input {id} type="number" class="input-field" {min} {max} {step} {required} bind:this={input} bind:value />
  <div class="steps">
    <div class="step up">
      <Button variant="step" label="Increase value" disabled={value !== undefined && max !== undefined && value >= max} onclick={() => change('up')}>
        <svg width="10" height="6" viewBox="0 0 10 6" aria-hidden="true"><path d="M1 5L5 1L9 5" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
      </Button>
    </div>
    <div class="step">
      <Button variant="step" label="Decrease value" disabled={value !== undefined && min !== undefined && value <= min} onclick={() => change('down')}>
        <svg width="10" height="6" viewBox="0 0 10 6" aria-hidden="true"><path d="M1 1L5 5L9 1" fill="none" stroke="currentColor" stroke-width="1.5" /></svg>
      </Button>
    </div>
  </div>
</div>

<style>
  .number-input { position: relative; width: 7rem; }
  input { width: 100%; box-sizing: border-box; padding-right: 1.8rem; appearance: textfield; }
  input::-webkit-inner-spin-button, input::-webkit-outer-spin-button { appearance: none; margin: 0; }
  .steps { position: absolute; top: 1px; right: 1px; bottom: 1px; width: 1.4rem; display: flex; flex-direction: column; border-left: 1px solid var(--blue); }
  .step { flex: 1; min-height: 0; }
  .up { border-bottom: 1px solid var(--blue); }
</style>
