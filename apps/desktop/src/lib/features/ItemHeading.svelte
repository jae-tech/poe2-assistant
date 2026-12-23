<script lang="ts">
  import type { Item } from '#lib/bindings/Item.ts';
  import { rarityLabel } from '#lib/labels.ts';

  let { item, size = 'large' }: { item: Item; size?: 'large' | 'small' } = $props();
  const facts = $derived(
    [
      item.name ? item.base : null,
      item.rarity === 'other' ? item.classText : `${rarityLabel[item.rarity]} ${item.classText}`,
      item.itemLevel !== null ? `아이템 레벨 ${item.itemLevel}` : null,
      item.corrupted ? '타락' : null,
      item.mirrored ? '복제' : null
    ].filter(Boolean)
  );
</script>

<div>
  <h1 class="title rarity-{item.rarity} leading-snug {size === 'large' ? 'text-[24px]' : 'text-[17px]'}">
    {item.name ?? item.base}
  </h1>
  <p class="text-[13px] text-muted">{facts.join(', ')}</p>
</div>
