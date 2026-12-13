<script lang="ts">
  import { untrack } from 'svelte';
  import type { AttachedImage } from '../types';
  import Window from './Window.svelte';
  import Button from './Button.svelte';
  import Slider from './Slider.svelte';
  import TextInput from './TextInput.svelte';
  import NumberInput from './NumberInput.svelte';
  import Dropdown from './Dropdown.svelte';

  let { query, attached, weight, limit, negative, negativeWeight, mediaType, loading, onclose, onsearch }: {
    query: string;
    attached: AttachedImage[];
    weight: number;
    limit: number;
    negative: string;
    negativeWeight: number;
    mediaType: string;
    loading: boolean;
    onclose: () => void;
    onsearch: (query: string, attached: AttachedImage[], weight: number, limit: number, negative: string, negativeWeight: number, mediaType: string) => void;
  } = $props();

  const mediaOptions = [
    { value: 'all', label: 'All media' },
    { value: 'image', label: 'Images' },
    { value: 'video', label: 'Videos' }
  ];

  const originalImages = untrack(() => attached);
  const originalUrls = new Set(originalImages.map((image) => image.previewUrl));
  let draftQuery = $state(untrack(() => query));
  let draftImages = $state<AttachedImage[]>(originalImages.map((image) => ({ ...image })));
  let draftWeight = $state(untrack(() => weight));
  let draftLimit = $state<number | undefined>(untrack(() => limit));
  let draftNegative = $state(untrack(() => negative));
  let draftNegativeWeight = $state(untrack(() => negativeWeight));
  let draftMediaType = $state(untrack(() => mediaType));
  let fileInput: HTMLInputElement | null = $state(null);
  let committed = false;

  $effect(() => () => {
    if (!committed) {
      for (const image of draftImages) {
        if (!originalUrls.has(image.previewUrl)) URL.revokeObjectURL(image.previewUrl);
      }
    }
  });

  function removeImage(index: number) {
    const image = draftImages[index];
    if (!image) return;
    if (!originalUrls.has(image.previewUrl)) URL.revokeObjectURL(image.previewUrl);
    draftImages.splice(index, 1);
    if (fileInput) fileInput.value = '';
  }

  function attach(files: FileList | null | undefined) {
    if (!files) return;
    for (const file of files) {
      draftImages.push({ file, name: file.name, previewUrl: URL.createObjectURL(file), weight: 1 });
    }
    if (fileInput) fileInput.value = '';
  }

  function reset() {
    while (draftImages.length > 0) removeImage(draftImages.length - 1);
    draftQuery = '';
    draftWeight = 0.5;
    draftLimit = 10;
    draftNegative = '';
    draftNegativeWeight = 0.5;
    draftMediaType = 'all';
  }

  function search() {
    if ((!draftQuery.trim() && draftImages.length === 0) || draftLimit === undefined || loading) return;
    committed = true;
    const keptUrls = new Set(draftImages.map((image) => image.previewUrl));
    for (const image of originalImages) {
      if (!keptUrls.has(image.previewUrl)) URL.revokeObjectURL(image.previewUrl);
    }
    onsearch(draftQuery, draftImages, draftWeight, draftLimit, draftNegative, draftNegativeWeight, draftMediaType);
  }
</script>

<Window title="ADVANCED SEARCH" {onclose}>
  <form class="advanced" onsubmit={(event) => { event.preventDefault(); search(); }}>
    <section>
      <h2>Find</h2>
      <div class="row">
        <label for="advanced-query">text</label>
        <TextInput id="advanced-query" bind:value={draftQuery} />
      </div>
      <div class="row">
        <span class="label">images</span>
        <div class="image-options">
          {#each draftImages as image, index (image.previewUrl)}
            <div class="image">
              <img src={image.previewUrl} alt="" />
              <span class="image-name">{image.name}</span>
              <label for={`image-weight-${index}`}>weight</label>
              <Slider id={`image-weight-${index}`} bind:value={image.weight} />
              <output for={`image-weight-${index}`}>{image.weight.toFixed(1)}</output>
              <Button variant="remove" onclick={() => removeImage(index)} label={`Remove ${image.name}`}>×</Button>
            </div>
          {/each}
          <input type="file" accept="image/*" multiple hidden bind:this={fileInput} onchange={() => attach(fileInput?.files)} />
          <Button variant="bracket" onclick={() => fileInput?.click()}>[ + add images ]</Button>
        </div>
      </div>
      {#if draftImages.length > 0 && draftQuery.trim()}
        <div class="row">
          <label for="advanced-weight">balance</label>
          <div class="slider">
            <span>images</span>
            <Slider id="advanced-weight" bind:value={draftWeight} />
            <span>text</span>
            <output for="advanced-weight">{draftWeight.toFixed(1)}</output>
          </div>
        </div>
      {/if}
    </section>

    <section>
      <h2>Steer away</h2>
      <div class="row">
        <label for="advanced-negative">text</label>
        <TextInput id="advanced-negative" bind:value={draftNegative} />
      </div>
      <div class="row">
        <label for="negative-weight">weight</label>
        <div class="slider">
          <Slider id="negative-weight" bind:value={draftNegativeWeight} />
          <output for="negative-weight">{draftNegativeWeight.toFixed(1)}</output>
        </div>
      </div>
    </section>

    <section>
      <h2>Results</h2>
      <div class="row">
        <span class="label">media</span>
        <Dropdown id="advanced-media" label="Media type" options={mediaOptions} bind:value={draftMediaType} />
      </div>
      <div class="row">
        <label for="advanced-limit">limit</label>
        <NumberInput id="advanced-limit" min={1} max={100} bind:value={draftLimit} required />
      </div>
    </section>

    <div class="actions">
      <Button variant="reset" onclick={reset}>[ reset ]</Button>
      <Button variant="dialog" onclick={onclose}>CANCEL</Button>
      <Button type="submit" variant="dialog-primary" disabled={loading || (!draftQuery.trim() && draftImages.length === 0)}>SEARCH</Button>
    </div>
  </form>
</Window>

<style>
  .advanced { width: 100%; }
  section { padding: 0.8rem 0; border-bottom: 1px dotted var(--blue); }
  section:first-child { padding-top: 0; }
  h2 { margin: 0 0 0.8rem; font-size: 0.9rem; color: var(--foreground); }
  .row { display: grid; grid-template-columns: 7rem minmax(0, 1fr); align-items: center; gap: 0.8rem; margin-top: 0.65rem; }
  label, .label, .slider { color: var(--cyan); }
  .image-options { min-width: 0; }
  .image { display: flex; align-items: center; gap: 0.6rem; padding: 0.3rem; border: 1px solid var(--blue); }
  .image + .image { margin-top: 0.4rem; }
  .image :global(input[type='range']) { flex: 0 1 8rem; }
  .image img { width: 32px; height: 32px; object-fit: cover; }
  .image-name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .slider { display: flex; align-items: center; gap: 0.8rem; }
  output { min-width: 2rem; color: var(--foreground); }
  .actions { display: flex; align-items: center; gap: 0.6rem; padding-top: 0.8rem; }
  @media (max-width: 480px) { .row { grid-template-columns: 1fr; gap: 0.3rem; } }
</style>
