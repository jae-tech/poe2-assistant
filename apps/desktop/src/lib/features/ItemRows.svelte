<script lang="ts">
  import type { ListedItem } from '#lib/bindings/ListedItem.ts';
  import { when } from '#lib/format.ts';
  import { actionTone } from '#lib/labels.ts';

  let { items }: { items: ListedItem[] } = $props();
</script>

{#each items as { analysis: a, at } (a.itemKey)}
  <a
    href="/items?key={encodeURIComponent(a.itemKey)}"
    class="grid grid-cols-[104px_1fr_auto] items-baseline gap-3 border-t border-line px-4 py-2 first:border-0 hover:bg-active"
  >
    <strong class={actionTone[a.advice.action]}>{a.advice.label}</strong>
    <span class="min-w-0">
      <span class="title rarity-{a.item.rarity}">{a.item.name ?? a.item.base}</span>
      <span class="ml-2 text-[13px] text-muted">{a.advice.reasons[0] ?? ''}</span>
    </span>
    <span class="text-[12px] text-muted">{when(at)}</span>
  </a>
{/each}
