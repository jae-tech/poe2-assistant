<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { BuildView } from '#lib/bindings/BuildView.ts';
  import type { CharacterView } from '#lib/bindings/CharacterView.ts';
  import type { ListedItem } from '#lib/bindings/ListedItem.ts';
  import type { SettingsView } from '#lib/bindings/SettingsView.ts';
  import { nextSteps } from '#lib/profile.ts';
  import ItemRows from '#lib/features/ItemRows.svelte';

  let character = $state<CharacterView | null>(null);
  let build = $state.raw<BuildView | null>(null);
  let recent = $state<ListedItem[]>([]);
  let settings = $state<SettingsView | null>(null);

  onMount(() =>
    live(async () => {
      [character, build, settings] = await Promise.all([api.characterView(), api.buildView(), api.settingsView()]);
      recent = await api.recentItems();
    })
  );

  const me = $derived(character?.active ?? null);
  const empty = $derived((character?.slots ?? []).filter((s) => !s.item));
  const steps = $derived(me ? nextSteps(me, empty.map((s) => s.label), build !== null) : []);
  const resistances = $derived(
    me
      ? ([
          ['화염', me.stats.fireResistance, me.targets.fireResistance],
          ['냉기', me.stats.coldResistance, me.targets.coldResistance],
          ['번개', me.stats.lightningResistance, me.targets.lightningResistance],
          ['카오스', me.stats.chaosResistance, me.targets.chaosResistance]
        ] as const)
      : []
  );
  const about = $derived(
    me ? [me.stats.level && `${me.stats.level}레벨`, me.className, me.ascendancy, me.mainSkill].filter(Boolean).join(', ') : ''
  );
</script>

<main class="min-w-0 flex-1 overflow-y-auto">
  <div class="mx-auto flex max-w-[1080px] flex-col gap-6 p-6">
    {#if character && !me}
      <section class="plate">
        <h1 class="title text-[22px]">캐릭터를 먼저 등록해 주세요</h1>
        <p class="mt-1">레벨과 저항, 착용 장비를 알아야 새 아이템이 나은지 비교할 수 있습니다.</p>
        <a class="btn btn-main mt-3 inline-block" href="/character">캐릭터 등록</a>
      </section>
    {:else if me}
      <section>
        <h1 class="title text-[28px] leading-tight">{me.name}</h1>
        <p class="text-muted">{about || '레벨과 직업을 아직 입력하지 않았습니다.'}</p>
      </section>
      {#if steps.length}
        <section class="plate">
          <h2 class="title mb-1 text-[17px]">다음 행동</h2>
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
              {#each resistances as [label, now, target] (label)}
                {const short = $derived(now !== null && target !== null && now < target)}
                <tr class="border-t border-line first:border-0">
                  <td class="py-1.5">{label}</td>
                  <td class="text-right {short ? 'text-negative' : ''}">{now === null ? '입력 안 함' : `${now}%`}</td>
                  <td class="w-32 text-right text-[13px] text-muted">
                    {target === null ? '목표 없음' : short ? `목표까지 ${target - now!}%` : `목표 ${target}%`}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
          <a class="mt-2 inline-block text-[13px] text-accent underline underline-offset-4" href="/character">능력치와 목표 고치기</a>
        </section>
        <section class="panel">
          <h2 class="title mb-2 text-[15px]">착용 장비</h2>
          {#if empty.length}
            <p>아직 등록하지 않은 자리: {empty.map((s) => s.label).join(', ')}</p>
          {:else}
            <p>모든 자리에 장비를 등록했습니다.</p>
          {/if}
          <a class="mt-2 inline-block text-[13px] text-accent underline underline-offset-4" href="/character/gear">장비 보기</a>
        </section>
      </div>
    {/if}

    <section>
      <h2 class="title mb-2 text-[17px]">최근 분석</h2>
      {#if recent.length}
        <div class="border border-line bg-panel"><ItemRows items={recent.slice(0, 6)} /></div>
      {:else if settings}
        <p class="text-muted">
          게임에서 아이템에 마우스를 올려 Ctrl+C로 복사한 뒤 <kbd class="border border-bronze px-1.5 text-text">{settings.settings.hotkeys.analyze}</kbd>를
          누르세요. 결과가 게임 위에 뜹니다.
        </p>
      {/if}
      {#if settings?.takenHotkeys.length}
        <p class="mt-2 text-[13px] text-negative">
          {settings.takenHotkeys.join(', ')} 단축키를 다른 프로그램이 쓰고 있습니다.
          <a class="underline" href="/settings">단축키 바꾸기</a>
        </p>
      {/if}
    </section>
  </div>
</main>
