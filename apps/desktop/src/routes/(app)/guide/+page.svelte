<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { CampaignView } from '#lib/bindings/CampaignView.ts';
  import type { Progress } from '#lib/bindings/Progress.ts';

  let view = $state.raw<CampaignView | null>(null);
  let error = $state('');

  onMount(() => live(async () => (view = await api.campaignView())));

  const progress = $derived(view?.progress ?? null);
  const done = $derived(new Set(progress?.rewards));
  const logged = $derived(new Set(progress?.fromLog.rewards));
  const acts = $derived([...new Set(view?.rewards.map((r) => r.act))]);
  const points = $derived(progress?.points ?? null);
  const next = $derived(points === null ? undefined : view?.ascents.find((a) => a.points > points));

  async function save(progress: Progress) {
    error = '';
    // Shown at once, so that quick clicks build on each other.
    if (view) view = { ...view, progress };
    try {
      await api.saveProgress(progress);
    } catch (e) {
      error = String(e);
      view = await api.campaignView();
    }
  }

  function mark(ids: string[], has: boolean) {
    if (!progress) return;
    const rewards = new Set(progress.rewards);
    for (const id of ids) has ? rewards.add(id) : rewards.delete(id);
    void save({ ...progress, rewards: [...rewards] });
  }
</script>

<main class="min-w-0 flex-1 overflow-y-auto">
  {#if view}
    <div class="mx-auto flex max-w-[860px] flex-col gap-6 p-6">
      <div>
        <h1 class="title text-[22px]">가이드</h1>
        <p class="text-[13px] text-muted">
          {view.patch} 버전 기준이며 {view.checked.replaceAll('-', '. ')}에 확인했습니다. 받은 보상은 게임 로그에서 찾아 자동으로 표시합니다. 로그에 없는 것은 직접 표시해 주세요.
        </p>
        {#if !progress}
          <p class="mt-2">표시하려면 먼저 <a class="text-accent underline underline-offset-4" href="/character">캐릭터를 등록</a>하세요.</p>
        {/if}
        {#if error}<p class="mt-2 text-negative" role="alert">{error}</p>{/if}
      </div>

      <section class="plate">
        <h2 class="title text-[17px]">전직 시련</h2>
        <fieldset class="mt-2 flex flex-wrap items-center gap-x-5 gap-y-1" disabled={!progress}>
          <legend class="sr-only">얻은 전직 포인트</legend>
          <span class="text-muted" aria-hidden="true">얻은 전직 포인트</span>
          {#each [0, ...view.ascents.map((a) => a.points)] as n (n)}
            <label class="flex items-center gap-1.5">
              <input
                class="accent-accent"
                type="radio"
                name="points"
                checked={points === n}
                onchange={() => progress && save({ ...progress, points: n })}
              />
              {n}점
            </label>
          {/each}
        </fieldset>
        {#if next}
          <h3 class="mt-3 font-semibold">다음 목표: 전직 포인트 {next.points}점</h3>
          {#if view.level !== null && view.level < next.level}
            <p class="text-[13px] text-muted">지역 레벨 {next.level}부터 갈 수 있습니다. 지금은 {view.level}레벨입니다.</p>
          {/if}
          {#if next.routes.length > 1}<p class="text-[13px] text-muted">아래 중 하나만 통과하면 됩니다.</p>{/if}
          <div class="mt-2 grid gap-4 {next.routes.length > 1 ? 'grid-cols-2' : ''}">
            {#each next.routes as r (r.trial)}
              <div class="border-t border-line pt-2">
                <h4 class="title text-[15px] text-accent">{r.trial}</h4>
                <p>{r.ticket} <span class="text-muted">(시련 수 {r.count})</span></p>
                <p class="text-[13px] text-muted">{r.where}</p>
                <p class="mt-1 text-[13px]">{r.goal}</p>
              </div>
            {/each}
          </div>
          <p class="mt-3 text-[13px] text-muted">
            입장 아이템을 게임에서 Ctrl+C로 복사해 분석하면 다음 전직에 쓸 수 있는지 알려 드립니다.
            {#if next.points > 4}실패하면 입장 아이템이 사라집니다.{/if}
          </p>
        {:else if points !== null}
          <p class="mt-3">전직 포인트 8점을 모두 얻었습니다.</p>
        {:else if progress}
          <p class="mt-3 text-muted">게임 로그에서 찍은 전직 패시브를 찾지 못했습니다. 얻은 전직 포인트를 선택하면 다음에 갈 시련을 안내합니다.</p>
        {/if}
      </section>

      <section>
        <h2 class="title text-[17px]">퀘스트 보상</h2>
        <p class="text-[13px] text-muted">한 번 받으면 영구히 남는 보상입니다. {done.size} / {view.rewards.length}개를 받았습니다.</p>
        {#each acts as act (act)}
          {const rewards = $derived(view.rewards.filter((r) => r.act === act))}
          {const all = $derived(rewards.every((r) => done.has(r.id)))}
          <div class="mt-5">
            <div class="mb-1 flex items-center gap-3">
              <h3 class="title text-[15px]">{act}막</h3>
              <span class="text-[13px] text-muted">{rewards.filter((r) => done.has(r.id)).length} / {rewards.length}</span>
              <button
                class="btn ml-auto"
                disabled={!progress}
                aria-label="{act}막 {all ? '표시 모두 해제' : '모두 받음'}"
                onclick={() => mark(rewards.map((r) => r.id), !all)}
              >
                {all ? '표시 모두 해제' : '모두 받음'}
              </button>
            </div>
            <ul class="border border-line bg-panel">
              {#each rewards as r (r.id)}
                {const got = $derived(done.has(r.id))}
                <li class="border-t border-line first:border-0">
                  <label class="flex cursor-pointer items-start gap-3 px-4 py-2.5 hover:bg-active">
                    <input
                      class="mt-1 accent-accent"
                      type="checkbox"
                      disabled={!progress}
                      checked={got}
                      onchange={(e) => mark([r.id], e.currentTarget.checked)}
                    />
                    <span class="min-w-0 flex-1 {got ? 'text-muted' : ''}">
                      <span class="font-semibold">{r.reward}</span>
                      {#each r.choices as c (c)}<span class="block text-[13px]">· {c}</span>{/each}
                      <span class="block text-[13px] text-muted">{r.how}</span>
                      {#if r.note}<span class="block text-[13px] text-muted">{r.note}</span>{/if}
                    </span>
                    <span class="w-40 shrink-0 text-right text-[13px] text-muted">{r.area}<br />지역 레벨 {r.level}{#if got && logged.has(r.id)}<br />로그에서 확인{/if}</span>
                  </label>
                </li>
              {/each}
            </ul>
          </div>
        {/each}
      </section>
    </div>
  {/if}
</main>
