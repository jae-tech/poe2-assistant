<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { Run } from '#lib/bindings/Run.ts';
  import type { TrialView } from '#lib/bindings/TrialView.ts';
  import TrialChoices from '#lib/features/TrialChoices.svelte';
  import TrialPick from '#lib/features/TrialPick.svelte';

  let view = $state.raw<TrialView | null>(null);
  let trialKey = $state('');
  let error = $state('');
  let confirming = $state(false);

  onMount(() =>
    live(async () => {
      const [trial, settings] = await Promise.all([api.trialView(), api.settingsView()]);
      view = trial;
      trialKey = settings.settings.hotkeys.trial;
    })
  );

  const label = (id: string, step: number) => view?.known.find((k) => k.id === id)?.steps[step - 1] ?? id;

  async function save(change: Partial<Run>) {
    if (!view) return;
    error = '';
    confirming = false;
    try {
      await api.saveTrial({ ...view.run, ...change });
    } catch (e) {
      error = String(e);
    }
  }
  function take(id: string, step: number) {
    const others = view!.run.taken.filter((t) => t.id !== id);
    void save({ taken: [...others, { id, step }] });
  }
</script>

{#if view}
  <div class="mx-auto flex max-w-[860px] flex-col gap-6 p-6">
    <div>
      <h1 class="title text-[22px]">혼돈의 시련 선택지</h1>
      <p class="text-[13px] text-muted">
        게임의 선택지에 마우스를 올리고 {trialKey} 키를 누르면 화면을 한 번 캡처해 글자를 읽습니다. 캡처한 화면은 저장하지 않습니다. 세 선택지를 모두 읽으면 내 캐릭터에게 덜 불리한 것을 추천합니다.
      </p>
      <p class="mt-1 text-[13px] text-muted">
        {view.patch} 버전 기준이며 {view.checked.replaceAll('-', '. ')}에 확인했습니다. 위험도는 직접 정한 기준이며 아직 시험 중입니다.
      </p>
      {#if error}<p class="mt-2 text-negative" role="alert">{error}</p>{/if}
    </div>

    <section>
      <h2 class="title mb-2 text-[17px]">이번 선택지</h2>
      <TrialChoices {view} {trialKey} />
      {#if view.run.offered.length < 3}
        {const offered = $derived(view.run.offered)}
        <TrialPick
          known={view.known}
          action="직접 추가"
          onpick={(id, step) => save({ offered: [...offered.filter((o) => o.id !== id), { id, step, sure: true }] })}
        />
      {/if}
    </section>

    <section>
      <div class="mb-1 flex items-center gap-3">
        <h2 class="title text-[17px]">지금까지 고른 선택지</h2>
        <span class="ml-auto flex items-center gap-2 text-[13px]">
          {#if confirming}
            고른 선택지를 모두 지웁니다.
            <button class="btn" onclick={() => save({ taken: [], offered: [] })}>초기화</button>
            <button class="btn btn-quiet" onclick={() => (confirming = false)}>취소</button>
          {:else}
            <button class="btn" disabled={!view.run.taken.length && !view.run.offered.length} onclick={() => (confirming = true)}>새 시련 시작</button>
          {/if}
        </span>
      </div>
      <p class="text-[13px] text-muted">다음 선택지를 비교할 때 함께 고려합니다. 내기로 등급이 바뀌었다면 직접 고쳐 주세요.</p>
      {#if view.run.taken.length}
        <ul class="mt-2 border border-line bg-panel">
          {#each view.run.taken as t (t.id)}
            <li class="flex items-center gap-3 border-t border-line px-4 py-2 first:border-0">
              <span class="flex-1">{label(t.id, t.step)}</span>
              <button class="btn btn-quiet text-[13px]" aria-label="{label(t.id, t.step)} 삭제" onclick={() => save({ taken: view!.run.taken.filter((o) => o.id !== t.id) })}>삭제</button>
            </li>
          {/each}
        </ul>
      {/if}
      <TrialPick known={view.known} action="추가 또는 등급 변경" onpick={take} />
    </section>

    <section class="text-[13px]">
      <h2 class="title mb-1 text-[17px]">비교 기준</h2>
      <p>{view.traits.length ? view.traits.join(', ') : '아직 반영한 캐릭터 정보가 없습니다.'}</p>
      {#if view.missing.length}
        <p class="text-muted">
          {view.missing.join(', ')} 정보가 없습니다. <a class="text-accent underline underline-offset-4" href="/character">캐릭터</a>에서 입력하면 더 정확하게 비교합니다.
        </p>
      {/if}
    </section>
  </div>
{/if}
