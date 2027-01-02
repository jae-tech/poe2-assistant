<script lang="ts">
  import { goto } from '$app/navigation';
  import { api } from '#lib/api.ts';
  import type { Analysis } from '#lib/bindings/Analysis.ts';
  import Advice from './Advice.svelte';
  import CompareTable from './CompareTable.svelte';
  import CraftPanel from './CraftPanel.svelte';
  import EnhancePanel from './EnhancePanel.svelte';
  import FilterPanel from './FilterPanel.svelte';
  import FitPanel from './FitPanel.svelte';
  import ItemActions from './ItemActions.svelte';
  import ItemHeading from './ItemHeading.svelte';
  import JewelPanel from './JewelPanel.svelte';
  import ModList from './ModList.svelte';
  import PricePanel from './PricePanel.svelte';
  import ResalePanel from './ResalePanel.svelte';
  import UsagePanel from './UsagePanel.svelte';
  import ValuePanel from './ValuePanel.svelte';

  let { data, league = '', saved = false }: { data: Analysis; league?: string; saved?: boolean } = $props();
  async function openTrade(raw: string, loose: boolean) {
    await api.openTradePage(raw, loose);
    await goto('/trade');
  }
  const jewel = $derived(data.item.class === 'jewel');
</script>

<article class="mx-auto flex max-w-[1080px] flex-col gap-4 p-6">
  <ItemHeading item={data.item} />
  <Advice {data} />
  <ItemActions item={data.item} slots={data.fit.slots} {saved} {openTrade} />

  {#if data.usage}
  <div class="details grid items-start gap-4">
    <div class="flex flex-col gap-4">
      <section class="panel"><h2 class="title mb-2 text-[15px]">아이템 설명</h2><UsagePanel usage={data.usage} /></section>
      {#if data.item.mods.length}
        <section class="panel"><h2 class="title mb-2 text-[15px]">옵션</h2><ModList item={data.item} /></section>
      {/if}
    </div>
    <section class="panel">
      <h2 class="mb-2 text-[13px] text-muted">시세</h2>
      {#if data.usage.total}<p class="mb-1">{data.usage.total}</p>{/if}
      <PricePanel {data} {league} />
    </section>
  </div>
  {:else}
  <div class="judgements grid border border-line bg-panel">
    {#if data.fit.jewel && data.item.identified}
      <section class="p-4"><h2 class="mb-2 text-[13px] text-muted">옵션별 도움</h2><JewelPanel fit={data.fit.jewel} /></section>
    {:else}
      <section class="p-4">
        <h2 class="mb-2 text-[13px] text-muted">아이템 점수</h2><ValuePanel value={data.value} />
        {#if data.craft}<h2 class="mt-4 mb-2 text-[13px] text-muted">제작 가치</h2><CraftPanel craft={data.craft} />{/if}
      </section>
    {/if}
    <section class="p-4">
      <h2 class="mb-2 text-[13px] text-muted">{data.profileName ? `${data.profileName} 기준` : '내 캐릭터 기준'}</h2>
      <FitPanel fit={data.fit} itemClass={data.item.class} />
    </section>
    <section class="p-4">
      {#if data.resale}
        <h2 class="mb-2 text-[13px] text-muted">판매 가치</h2>
        <div class="mb-4"><ResalePanel resale={data.resale} /></div>
      {/if}
      {#if data.filter}
        <h2 class="mb-2 text-[13px] text-muted">아이템 필터</h2>
        <div class="mb-4"><FilterPanel filter={data.filter} /></div>
      {/if}
      <h2 class="mb-2 text-[13px] text-muted">시세</h2><PricePanel {data} {league} />
    </section>
  </div>

  <div class="details grid items-start gap-4">
    <div class="flex flex-col gap-4">
      <section class="panel"><h2 class="title mb-2 text-[15px]">옵션</h2><ModList item={data.item} /></section>
      {#if data.enhance}
        <section class="panel"><h2 class="title mb-1 text-[15px]">강화 안내</h2><EnhancePanel enhance={data.enhance} /></section>
      {/if}
    </div>
    <div class="flex flex-col gap-4">
      {#each data.fit.slots.filter((s) => s.replaces.length) as slot (slot.slot)}
        <section class="panel">
          <h2 class="title text-[15px]">{slot.slotLabel} 비교</h2>
          <p class="mb-2 text-[13px] text-muted">{jewel ? '교체할 주얼' : '교체할 장비'}: {slot.replaces.join(', ')}</p>
          {#each slot.warnings as w (w)}<p class="mb-1 text-[13px] text-negative">{w}</p>{/each}
          <CompareTable {slot} />
        </section>
      {/each}
      {#each data.fit.slots.filter((s) => !s.replaces.length) as slot (slot.slot)}
        <section class="panel">
          <h2 class="title mb-1 text-[15px]">{slot.slotLabel}</h2>
          <p class="text-[13px]">{jewel ? '등록한 주얼이 없습니다. 착용 중인 주얼을' : '등록한 장비가 없습니다. 착용 중인 장비를'} 등록하면 비교할 수 있습니다.</p>
        </section>
      {/each}
    </div>
  </div>
  {/if}
</article>

<style>
  article { container-type: inline-size; }
  .judgements { grid-template-columns: repeat(3, minmax(0, 1fr)); }
  .judgements section + section { border-left: 1px solid var(--color-line); }
  .details { grid-template-columns: minmax(0, 6fr) minmax(0, 5fr); }
  @container (max-width: 680px) {
    .judgements, .details { grid-template-columns: minmax(0, 1fr); }
    .judgements section + section { border-left: 0; border-top: 1px solid var(--color-line); }
  }
</style>
