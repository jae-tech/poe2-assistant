<script lang="ts">
  import { onMount } from 'svelte';
  import { listen } from '@tauri-apps/api/event';
  import type { Mark } from '#lib/bindings/Mark.ts';
  import { arrow } from '#lib/map.ts';

  // The one to go to first is the first.
  let marks = $state.raw<Mark[]>([]);
  let width = $state(0);
  let height = $state(0);
  const size = $derived(height / 100);
  const first = $derived(marks[0]);
  const pointer = $derived(first ? arrow(first, width, height) : null);

  onMount(() => {
    // The window is transparent and lies over the whole game.
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    const stop = listen<Mark[]>('map-changed', (e) => (marks = e.payload));
    return () => void stop.then((f) => f());
  });
</script>

<svelte:window bind:innerWidth={width} bind:innerHeight={height} />

<svg class="fixed inset-0" {width} {height} aria-hidden="true">
  {#each marks as mark, i (i)}
    <g transform="translate({mark.x * width} {mark.y * height}) scale({size})">
      {#if i === 0}
        <circle r="1.7" fill="none" stroke="var(--color-base)" stroke-width="0.9" />
        <circle r="1.7" fill="none" stroke="var(--color-accent)" stroke-width="0.45" />
        <circle r="0.7" fill="var(--color-accent)" stroke="var(--color-base)" stroke-width="0.2" />
      {:else}
        <circle r="0.75" fill="var(--color-base)" stroke="var(--color-accent)" stroke-width="0.3" />
      {/if}
    </g>
  {/each}
  {#if pointer}
    <path
      transform="translate({pointer.x} {pointer.y}) rotate({pointer.turn}) scale({size})"
      d="M2.2 0 L-1.3 -1.5 L-0.5 0 L-1.3 1.5 Z"
      fill="var(--color-accent)"
      stroke="var(--color-base)"
      stroke-width="0.35"
      stroke-linejoin="round"
    />
  {/if}
</svg>
