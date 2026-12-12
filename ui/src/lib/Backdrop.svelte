<script lang="ts">
  import { onMount } from 'svelte';

  let { theme = 'dark' }: { theme?: string } = $props();

  const SCALE = 4;

  let canvas: HTMLCanvasElement | null = $state(null);
  let worker: Worker | null = null;

  function readHex(name: string): [number, number, number] {
    const value = getComputedStyle(document.documentElement)
      .getPropertyValue(name)
      .trim()
      .replace('#', '');

    return [0, 2, 4].map(
      (offset) => parseInt(value.slice(offset, offset + 2), 16)
    ) as [number, number, number];
  }

  function size() {
    return {
      width: Math.ceil(innerWidth / SCALE),
      height: Math.ceil(innerHeight / SCALE)
    };
  }

  function colours() {
    return { fg: readHex('--foreground'), bg: readHex('--background') };
  }

  onMount(() => {
    if (!canvas || !('transferControlToOffscreen' in canvas)) {
      return;
    }

    worker = new Worker(new URL('./backdrop.worker.js', import.meta.url), { type: 'module' });
    const offscreen = canvas.transferControlToOffscreen();
    const still = matchMedia('(prefers-reduced-motion: reduce)').matches;
    worker.postMessage({ canvas: offscreen, still, ...size(), ...colours() }, [offscreen]);

    const onResize = () => worker?.postMessage(size());
    addEventListener('resize', onResize);

    return () => {
      removeEventListener('resize', onResize);
      worker?.terminate();
      worker = null;
    };
  });

  $effect(() => {
    void theme;
    worker?.postMessage(colours());
  });
</script>

<canvas bind:this={canvas} class="backdrop" aria-hidden="true"></canvas>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    width: 100vw;
    height: 100vh;
    z-index: -1;
    pointer-events: none;
    image-rendering: pixelated;
  }
</style>
