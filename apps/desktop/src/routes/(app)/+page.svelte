<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { BuildView } from '#lib/bindings/BuildView.ts';
  import type { CampaignView } from '#lib/bindings/CampaignView.ts';
  import type { CharacterView } from '#lib/bindings/CharacterView.ts';
  import type { ListedItem } from '#lib/bindings/ListedItem.ts';
  import type { Roadmap } from '#lib/bindings/Roadmap.ts';
  import type { SettingsView } from '#lib/bindings/SettingsView.ts';
  import { isJewel } from '#lib/labels.ts';
  import { nextSteps, resistances as elements, withCalculated } from '#lib/profile.ts';
  import GameStart from '#lib/features/GameStart.svelte';
  import ItemRows from '#lib/features/ItemRows.svelte';
  import RoadmapSteps from '#lib/features/RoadmapSteps.svelte';

  let character = $state<CharacterView | null>(null);
  let build = $state.raw<BuildView | null>(null);
  let roadmap = $state.raw<Roadmap | null>(null);
  let campaign = $state.raw<CampaignView | null>(null);
  let recent = $state<ListedItem[]>([]);
  let settings = $state<SettingsView | null>(null);

  onMount(() =>
    live(async () => {
      [character, build, settings, roadmap, campaign] = await Promise.all([
        api.characterView(),
        api.buildView(),
        api.settingsView(),
        api.roadmap(),
        api.campaignView()
      ]);
      recent = await api.recentItems();
    })
  );

  const typed = $derived(character?.active ?? null);
  const me = $derived(typed && withCalculated(typed, character?.calculated ?? null));
  const empty = $derived((character?.slots ?? []).filter((s) => !s.item && !s.covered && !isJewel(s.slot)));
  const steps = $derived(me ? nextSteps(me, empty.map((s) => s.label), build !== null, campaign?.steps) : []);
  const resistances = $derived(
    me ? elements.map(([key, label]) => ({ label, now: me.stats[key], target: me.targets[key], typed: typed?.stats[key] != null })) : []
  );
  const about = $derived(
    me ? [me.stats.level && `${me.stats.level}레벨`, me.className, me.ascendancy, me.mainSkill].filter(Boolean).join(', ') : ''
  );
</script>

<main class="min-w-0 flex-1 overflow-y-auto">
  <div class="mx-auto flex max-w-[1080px] flex-col gap-6 p-6">
    {#if character}<GameStart {character} {about} />{/if}
    {#if me}
      {#if roadmap}
        <RoadmapSteps {roadmap} {me} />
      {:else if steps.length}
        <section class="plate">
          <h2 class="title mb-1 text-[17px]">지금 할 일</h2>
          <ul class="space-y-1">
            {#each steps as s (s.text)}
              <li><a class="underline decoration-bronze underline-offset-4 hover:text-accent" href={s.href}>{s.text}</a></li>
            {/each}
          </ul>
        </section>
      {/if}
      <div class="grid grid-cols-2 gap-4">
        <section class="panel">
          <h2 class="title mb-2 text-[15px]">저항</h2>
          <table class="w-full">
            <tbody>
              {#each resistances as { label, now, target, typed } (label)}
                {const short = $derived(now !== null && target !== null && now < target)}
                <tr class="border-t border-line first:border-0">
                  <td class="py-1.5">{label}</td>
                  <td class="text-right {short ? 'text-negative' : ''}">{now === null ? '알 수 없음' : `${now}%`}</td>
                  <td class="w-16 text-right text-[13px] text-muted">{now !== null && !typed ? '계산값' : ''}</td>
                  <td class="w-32 text-right text-[13px] text-muted">
                    {target === null ? '목표 없음' : short ? `${target - now!}% 부족` : `목표 ${target}%`}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
          <a class="mt-2 inline-block text-[13px] text-accent underline underline-offset-4" href="/character">능력치와 목표 수정</a>
        </section>
        <section class="panel">
          <h2 class="title mb-2 text-[15px]">착용 장비</h2>
          {#if empty.length}
            <p>장비를 등록하지 않은 부위: {empty.map((s) => s.label).join(', ')}</p>
          {:else}
            <p>모든 부위의 장비를 등록했습니다.</p>
          {/if}
          <a class="mt-2 inline-block text-[13px] text-accent underline underline-offset-4" href="/character/gear">장비 관리</a>
        </section>
      </div>
    {/if}

    <section>
      <h2 class="title mb-2 text-[17px]">최근 분석한 아이템</h2>
      {#if recent.length}
        <div class="border border-line bg-panel"><ItemRows items={recent.slice(0, 6)} /></div>
      {:else if settings}
        <p class="text-muted">
          게임에서 아이템에 마우스를 올리고 Ctrl+C로 복사한 다음 <kbd class="border border-bronze px-1.5 text-text">{settings.settings.hotkeys.analyze}</kbd> 키를
          누르세요. 분석 결과가 게임 화면 위에 나타납니다.
        </p>
      {/if}
      {#if settings?.takenHotkeys.length}
        <p class="mt-2 text-[13px] text-negative">
          {settings.takenHotkeys.join(', ')} 단축키는 다른 프로그램에서 사용 중입니다.
          <a class="underline" href="/settings">단축키 변경</a>
        </p>
      {/if}
    </section>
  </div>
</main>
