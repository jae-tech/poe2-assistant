<script lang="ts">
  import type { Analysis } from '#lib/bindings/Analysis.ts';
  import Advice from './Advice.svelte';
  import CompareTable from './CompareTable.svelte';
  import EnhancePanel from './EnhancePanel.svelte';
  import FitPanel from './FitPanel.svelte';
  import ItemActions from './ItemActions.svelte';
  import ItemHeading from './ItemHeading.svelte';
  import ModList from './ModList.svelte';
  import PricePanel from './PricePanel.svelte';
  import ResalePanel from './ResalePanel.svelte';
  import ValuePanel from './ValuePanel.svelte';

  let { data, league = '', saved = false }: { data: Analysis; league?: string; saved?: boolean } = $props();
</script>

<article class="mx-auto flex max-w-[1080px] flex-col gap-4 p-6">
  <ItemHeading item={data.item} />
  <Advice {data} />
  <ItemActions item={data.item} {saved} />

  <div class="judgements grid border border-line bg-panel">
    <section class="p-4"><h2 class="mb-2 text-[13px] text-muted">아이템 점수</h2><ValuePanel value={data.value} /></section>
    <section class="p-4">
      <h2 class="mb-2 text-[13px] text-muted">{data.profileName ? `${data.profileName} 기준` : '내 캐릭터 기준'}</h2>
      <FitPanel fit={data.fit} />
    </section>
    <section class="p-4">
      {#if data.resale}
        <h2 class="mb-2 text-[13px] text-muted">판매 가치</h2>
        <div class="mb-4"><ResalePanel resale={data.resale} /></div>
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
          <p class="mb-2 text-[13px] text-muted">교체할 장비: {slot.replaces.join(', ')}</p>
          {#each slot.warnings as w (w)}<p class="mb-1 text-[13px] text-negative">{w}</p>{/each}
          <CompareTable {slot} />
        </section>
      {/each}
      {#each data.fit.slots.filter((s) => !s.replaces.length) as slot (slot.slot)}
        <section class="panel">
          <h2 class="title mb-1 text-[15px]">{slot.slotLabel}</h2>
          <p class="text-[13px]">등록한 장비가 없습니다. 착용 중인 장비를 등록하면 비교할 수 있습니다.</p>
        </section>
      {/each}
    </div>
  </div>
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
