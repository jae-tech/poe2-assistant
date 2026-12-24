<script lang="ts">
  import type { EquipSlot } from '#lib/bindings/EquipSlot.ts';
  import type { SlotView } from '#lib/bindings/SlotView.ts';
  import { isJewel } from '#lib/labels.ts';
  import ItemPicture from './ItemPicture.svelte';

  let { slots, selected, onselect }: { slots: SlotView[]; selected: EquipSlot | null; onselect: (slot: EquipSlot) => void } =
    $props();

  const belt: EquipSlot[] = ['lifeFlask', 'charm1', 'charm2', 'charm3', 'manaFlask'];
  const flasks = $derived(belt.flatMap((slot) => slots.find((s) => s.slot === slot) ?? []));
  const jewels = $derived(slots.filter((s) => isJewel(s.slot)));
  const weapon = $derived(slots.find((s) => s.slot === 'mainHand')?.item);
  const worn = $derived(slots.filter((s) => !isJewel(s.slot) && !belt.includes(s.slot)));
</script>

{#snippet cell(s: SlotView)}
  {const name = $derived(s.item ? (s.item.name ?? s.item.base) : null)}
  <button
    class="cell {s.item ? `rarity-${s.item.rarity}` : 'empty'}"
    style:grid-area={s.slot}
    data-slot={s.slot}
    aria-label="{s.label}: {name ?? (s.covered ? '양손 무기 착용 중' : '비어 있음')}"
    aria-pressed={selected === s.slot}
    title={name ?? s.label}
    onclick={() => onselect(s.slot)}
  >
    {#if s.item}
      <ItemPicture raw={s.item.raw} class="h-full w-full">
        <span class="name">{name}</span>
      </ItemPicture>
    {:else if s.covered && weapon}
      <!-- As in the game: the weapon again, faded. -->
      <ItemPicture raw={weapon.raw} class="covered h-full w-full">
        <span class="name">양손 무기</span>
      </ItemPicture>
    {:else}
      <span class="name">{s.label}</span>
    {/if}
  </button>
{/snippet}

<div class="gear border border-line bg-panel">
  <div class="worn">{#each worn as s (s.slot)}{@render cell(s)}{/each}</div>
  <div class="flasks">{#each flasks as s (s.slot)}{@render cell(s)}{/each}</div>
  {#if jewels.length}
    <div class="jewels">
      <h2 class="w-full text-[13px] text-muted">주얼</h2>
      {#each jewels as s (s.slot)}{@render cell(s)}{/each}
    </div>
  {/if}
</div>

<style>
  /* Squares as in the game: a slot is as large as the largest item it takes. */
  .gear {
    --square: 50px;
    --gap: 6px;
    flex-shrink: 0;
    padding: 18px;
  }
  .worn {
    display: grid;
    grid-template: repeat(6, var(--square)) / repeat(8, var(--square));
    gap: var(--gap);
    grid-template-areas:
      'mainHand mainHand .        helmet helmet .         offHand offHand'
      'mainHand mainHand .        helmet helmet amulet    offHand offHand'
      'mainHand mainHand ringLeft body   body   ringRight offHand offHand'
      'mainHand mainHand .        body   body   .         offHand offHand'
      '.        gloves   gloves   body   body   boots     boots   .'
      '.        gloves   gloves   belt   belt   boots     boots   .';
  }
  .flasks, .jewels { display: flex; gap: var(--gap); }
  .flasks { justify-content: center; align-items: flex-end; margin-top: 14px; }
  .flasks .cell, .jewels .cell { width: var(--square); height: var(--square); }
  .flasks .cell:first-child, .flasks .cell:last-child { height: calc(var(--square) * 2 + var(--gap)); }
  .flasks .cell:first-child { margin-right: 8px; }
  .flasks .cell:last-child { margin-left: 8px; }
  .jewels { flex-wrap: wrap; margin-top: 14px; border-top: 1px solid var(--color-line); padding-top: 10px; }

  .cell {
    display: flex;
    min-width: 0;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    border: 1px solid color-mix(in srgb, currentColor 45%, var(--color-line));
    border-radius: 2px;
    background: color-mix(in srgb, currentColor 7%, var(--color-well));
    padding: 3px;
  }
  .empty { border-color: var(--color-line); background: var(--color-well); color: var(--color-muted); }
  .cell :global(.covered img) { opacity: 0.3; }
  .cell:hover { background: color-mix(in srgb, currentColor 15%, var(--color-well)); }
  .cell[aria-pressed='true'] { border-color: var(--color-accent); box-shadow: 0 0 0 1px var(--color-accent); }
  .name {
    display: -webkit-box;
    overflow: hidden;
    font-size: 11px;
    line-height: 1.25;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 3;
    line-clamp: 3;
  }

  /* The information stays beside the slots down to the smallest window. */
  @media (max-width: 1180px) {
    .gear { --square: 44px; --gap: 5px; padding: 12px; }
    .name { font-size: 10px; line-height: 1.2; }
  }
</style>
