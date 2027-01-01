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
        <circle r="0.85" fill="none" stroke="var(--color-base)" stroke-opacity="0.6" stroke-width="0.3" />
        <circle r="0.85" fill="none" stroke="var(--color-accent)" stroke-width="0.13" />
        <circle r="0.36" fill="var(--color-accent)" />
      {:else}
        <circle r="0.34" fill="var(--color-accent)" fill-opacity="0.85" stroke="var(--color-base)" stroke-opacity="0.7" stroke-width="0.14" />
      {/if}
    </g>
  {/each}
  {#if pointer}
    {@const place = `translate(${pointer.x} ${pointer.y}) rotate(${pointer.turn}) scale(${size})`}
    {#each [{ colour: 'var(--color-base)', wide: 0.5 }, { colour: 'var(--color-accent)', wide: 0.24 }] as line (line.colour)}
      <path
        transform={place}
        d="M-0.4 -0.75 L0.4 0 L-0.4 0.75"
        fill="none"
        stroke={line.colour}
        stroke-width={line.wide}
        stroke-linecap="round"
        stroke-linejoin="round"
      />
    {/each}
  {/if}
</svg>
