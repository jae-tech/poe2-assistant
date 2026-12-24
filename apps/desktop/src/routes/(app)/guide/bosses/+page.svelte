<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { CampaignView } from '#lib/bindings/CampaignView.ts';
  import BossCard from '#lib/features/BossCard.svelte';

  let view = $state.raw<CampaignView | null>(null);
  onMount(() => live(async () => (view = await api.campaignView())));

  const guide = $derived(view?.bosses);
  const acts = $derived([...new Set(guide?.bosses.map((b) => b.act))]);
  const here = $derived(guide?.bosses.find((b) => b.area === view?.area));
  const rewardOf = (id: string | null) => view?.rewards.find((r) => r.id === id)?.reward;
</script>

{#if view && guide}
  <div class="mx-auto flex max-w-[860px] flex-col gap-6 p-6">
    <div>
      <h1 class="title text-[22px]">보스 공략</h1>
      <p class="text-[13px] text-muted">
        {guide.patch} 버전 기준이며 {guide.checked.replaceAll('-', '. ')}에 공개 공략을 비교해 정리했습니다. 5막과 6막의 보스만 있습니다. 보스가 있는 지역에 들어가면 게임 로그를 읽어 그 보스를 맨 위에 보여 줍니다.
      </p>
    </div>

    {#if here}
      <section aria-labelledby="here">
        <h2 id="here" class="title mb-2 text-[17px]">마지막으로 들어간 지역의 보스</h2>
        {#key here.name}<BossCard boss={here} reward={rewardOf(here.reward)} open />{/key}
      </section>
    {/if}

    {#each acts as act (act)}
      <section aria-labelledby="act-{act}">
        <h2 id="act-{act}" class="title mb-2 text-[17px]">{act}막</h2>
        <div class="flex flex-col gap-2">
          {#each guide.bosses.filter((b) => b.act === act) as boss (boss.name)}
            <BossCard {boss} reward={rewardOf(boss.reward)} />
          {/each}
        </div>
      </section>
    {/each}
  </div>
{/if}
