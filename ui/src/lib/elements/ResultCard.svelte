<script lang="ts">
  import type { SearchHit } from '../types';
  import { locationLabel } from '../types';
  import { fileName, fileUrl } from '../media';
  import ScoreBar from './ScoreBar.svelte';

  let { hit, onclick }: { hit: SearchHit; onclick: (hit: SearchHit) => void } = $props();

  let imageFailed: boolean = $state(false);
  let videoFailed: boolean = $state(false);

  const name = $derived(fileName(hit.path));
  const video = $derived(hit.location.kind === 'video');
  const url = $derived(fileUrl(hit.path));
  const range = $derived(locationLabel(hit));
</script>

<button
  type="button"
  class="card frame"
  onclick={() => onclick(hit)}
  aria-label={`Details for ${name}`}
>
  <span class="thumb">
    {#if video && !videoFailed}
      <video
        class="media"
        src={url}
        muted
        preload="metadata"
        playsinline
        onerror={() => (videoFailed = true)}
      ></video>
      <span class="badge">VIDEO</span>
    {:else if !video && !imageFailed}
      <img
        class="media"
        src={url}
        alt={name}
        loading="lazy"
        onerror={() => (imageFailed = true)}
      />
    {:else}
      <span class="fallback">{video ? 'VIDEO' : 'IMAGE'}</span>
    {/if}
  </span>
  <span class="meta">
    <span class="name">{name}</span>
    {#if range}
      <span class="range">{range}</span>
    {/if}
    <ScoreBar score={hit.score} width={72} />
  </span>
</button>

<style>
  .card {
    display: flex;
    flex-direction: column;
    gap: 0.5rem;
    padding: 0.5rem;
    background: var(--background);
    text-align: left;
    cursor: pointer;
  }
  .card:hover,
  .card:focus-visible {
    border-color: var(--light-cyan);
  }
  .thumb {
    position: relative;
    display: block;
    aspect-ratio: 4 / 3;
    overflow: hidden;
    background: var(--light-black);
    border: 1px solid var(--background);
  }
  .media {
    width: 100%;
    height: 100%;
    object-fit: cover;
    display: block;
  }
  .badge {
    position: absolute;
    top: 0.35rem;
    left: 0.35rem;
    background: var(--background);
    outline: 3px solid var(--background);
    color: var(--cyan);
    font-size: 0.68rem;
    padding: 0.05rem 0.3rem;
  }
  .fallback {
    display: grid;
    place-items: center;
    width: 100%;
    height: 100%;
    color: var(--cyan);
    font-size: 0.75rem;
  }
  .range {
    display: block;
    font-size: 0.68rem;
    color: var(--cyan);
  }
  .meta {
    display: flex;
    flex-direction: column;
    gap: 0.3rem;
    min-width: 0;
  }
  .name {
    display: block;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    font-size: 0.8rem;
    color: var(--foreground);
  }
</style>
