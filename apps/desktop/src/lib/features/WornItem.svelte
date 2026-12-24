<script lang="ts">
  import type { Item } from '#lib/bindings/Item.ts';
  import { printed, required } from '#lib/properties.ts';
  import ItemHeading from './ItemHeading.svelte';
  import ModList from './ModList.svelte';

  let { item }: { item: Item } = $props();
  const numbers = $derived(printed(item));
  const needs = $derived(required(item));
</script>

<ItemHeading {item} size="small" />
{#if numbers.length || needs}
  <dl class="mt-3 border-t border-line pt-2 text-[13px]">
    {#each numbers as [label, value] (label)}
      <div class="flex gap-2"><dt class="shrink-0 text-muted">{label}</dt><dd>{value}</dd></div>
    {/each}
    {#if needs}<div class="flex gap-2"><dt class="shrink-0 text-muted">요구 사항</dt><dd>{needs}</dd></div>{/if}
  </dl>
{/if}
<div class="mt-2 border-t border-line pt-1"><ModList {item} /></div>
