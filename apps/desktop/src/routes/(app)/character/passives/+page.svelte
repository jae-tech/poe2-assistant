<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { PassiveRow } from '#lib/bindings/PassiveRow.ts';
  import type { PassivesView } from '#lib/bindings/PassivesView.ts';
  import { counted, pointNotes } from '#lib/passives.ts';

  /** Enough to plan ahead without repeating the whole build. */
  const NEXT = 5;

  let view = $state.raw<PassivesView | null>(null);
  let loaded = $state(false);

  onMount(() =>
    live(async () => {
      view = await api.passivesView();
      loaded = true;
    })
  );

  const ordinary = $derived(view?.taken.filter((p) => !p.ascendancy) ?? []);
  const ascendancy = $derived(view?.taken.filter((p) => p.ascendancy) ?? []);
</script>

{#snippet rows(list: PassiveRow[])}
  <ul class="border border-line bg-panel">
    {#each list as p, i (i)}
      <li class="border-t border-line px-4 py-2 first:border-0">
        <span class="font-semibold">{p.name}</span>
        {#if p.ascendancy}<span class="ml-2 text-[13px] text-muted">전직</span>{/if}
        {#if p.near}<span class="ml-2 text-[13px] text-muted">{p.near} 근처</span>{/if}
        {#if p.note}
          <p class="text-[13px] text-muted">{p.note}</p>
        {:else if p.level !== null}
          <p class="text-[13px] text-muted">빌드 파일 기준 {p.level}레벨</p>
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

{#snippet names(list: PassiveRow[])}
  <ul class="flex flex-wrap gap-1.5">
    {#each counted(list) as p (p.name)}
      <li class="border border-line bg-well px-2 py-1 text-[13px]">
        {p.name}{#if p.count > 1}<span class="ml-1 text-muted">{p.count}개</span>{/if}
      </li>
    {/each}
  </ul>
{/snippet}

<div class="mx-auto flex max-w-[860px] flex-col gap-6 p-6">
  <div>
    <h1 class="title text-[22px]">찍은 패시브</h1>
    <p class="text-[13px] text-muted">
      게임 로그에 남은 기록으로 찾습니다. 로그에 남지 않은 변경이 있으면 실제와 다를 수 있습니다.
    </p>
  </div>
  {#if loaded && !view}
    <p>먼저 <a class="text-accent underline underline-offset-4" href="/character">캐릭터와 레벨을 등록</a>해 주세요.</p>
  {:else if view && !view.taken.length}
    <p>
      이 캐릭터가 패시브를 찍은 기록을 게임 로그에서 찾지 못했습니다.
      <a class="text-accent underline underline-offset-4" href="/settings/game">게임 연동 설정</a>에서 로그 읽기가 켜져 있는지 확인해 주세요.
    </p>
  {:else if view}
    <section class="panel">
      <p>
        <strong>{view.level}레벨, 찍은 패시브 {view.used}개</strong>{#if ascendancy.length}, 전직 패시브 {ascendancy.length}개{/if}
      </p>
      <p class="text-[13px] text-muted">
        받은 포인트: 레벨업 {view.fromLevels}점, 가이드에 표시된 퀘스트 보상 {view.fromQuests}점
      </p>
      {#if view.build !== null}
        <p class="text-[13px] text-muted">비교한 빌드 파일: {view.build}</p>
      {/if}
      {#if !view.whole}
        <p class="mt-2 text-negative" role="status">
          {#if view.since !== null && view.since > 2}
            게임 로그에 {view.since}레벨 전의 기록이 없습니다.
          {:else}
            게임 로그에 빠진 기록이 있는 것 같습니다.
          {/if}
          그래서 빠뜨린 패시브는 표시하지 않습니다.
        </p>
      {/if}
      {#each pointNotes(view) as note (note)}<p class="mt-2">{note}</p>{/each}
      {#if view.questsLeft}
        <p class="mt-2">
          지나온 지역의 퀘스트 보상 중 {view.questsLeft}점이 받지 않은 것으로 되어 있습니다.
          <a class="text-accent underline underline-offset-4" href="/guide">가이드에서 확인</a>
        </p>
      {/if}
    </section>

    {#if view.build === null}
      <p>
        <a class="text-accent underline underline-offset-4" href="/character/build">빌드 파일을 등록</a>하면 빠뜨린 패시브와 다음에 찍을 패시브를 보여줍니다.
      </p>
    {:else}
      {#if view.whole}
        <section>
          <h2 class="title text-[17px]">빠뜨린 패시브 {view.missing.length}개</h2>
          {#if view.missing.length}
            <p class="mb-2 text-[13px] text-muted">빌드에 없는 패시브 대신 찍었어야 할 패시브입니다.</p>
            {@render rows(view.missing)}
          {:else}
            <p>빠뜨린 패시브가 없습니다.</p>
          {/if}
        </section>
      {/if}
      {#if view.extra.length}
        <section>
          <h2 class="title text-[17px]">빌드에 없는 패시브 {view.extra.length}개</h2>
          <p class="mb-2 text-[13px] text-muted">
            다른 빌드 파일을 보고 찍었다면 <a class="text-accent underline underline-offset-4" href="/character/build">그 파일을 등록</a>해 주세요.
          </p>
          {@render rows(view.extra)}
        </section>
      {/if}
      {#if view.whole && view.next.length}
        <section>
          <h2 class="title mb-2 text-[17px]">다음에 찍을 패시브</h2>
          {@render rows(view.next.slice(0, NEXT))}
        </section>
      {/if}
    {/if}

    <section>
      <h2 class="title mb-2 text-[17px]">찍은 패시브 전체</h2>
      {@render names(ordinary)}
      {#if ascendancy.length}
        <h3 class="mt-3 mb-1.5 text-[13px] text-muted">전직</h3>
        {@render names(ascendancy)}
      {/if}
    </section>
  {/if}
</div>
