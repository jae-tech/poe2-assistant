<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { SekhemaRun } from '#lib/bindings/SekhemaRun.ts';
  import type { SekhemaView } from '#lib/bindings/SekhemaView.ts';
  import SekhemaPick from '#lib/features/SekhemaPick.svelte';
  import SekhemaRooms from '#lib/features/SekhemaRooms.svelte';

  let view = $state.raw<SekhemaView | null>(null);
  let trialKey = $state('');
  let error = $state('');
  let confirming = $state(false);
  let chosen = $state('');

  onMount(() =>
    live(async () => {
      const [sekhema, settings] = await Promise.all([api.sekhemaView(), api.settingsView()]);
      view = sekhema;
      trialKey = settings.settings.hotkeys.trial;
    })
  );

  const groups = $derived(
    view
      ? ([
          ['은혜', view.known.boons],
          ['고난', view.known.afflictions.filter((a) => a.id !== 'unknown')]
        ] as const)
      : []
  );
  const held = $derived(
    groups.flatMap(([kind, all]) => all.filter((e) => view!.run.held.includes(e.id)).map((e) => ({ ...e, kind })))
  );

  async function save(change: Partial<SekhemaRun>) {
    if (!view) return;
    error = '';
    confirming = false;
    try {
      await api.saveSekhema({ ...view.run, ...change });
    } catch (e) {
      error = String(e);
    }
  }
  function hold() {
    void save({ held: [...view!.run.held, chosen] });
    chosen = '';
  }
</script>

{#if view}
  <div class="mx-auto flex max-w-[860px] flex-col gap-6 p-6">
    <div>
      <h1 class="title text-[22px]">세케마의 시련 방</h1>
      <p class="text-[13px] text-muted">
        시련 지도에서 방에 마우스를 올리고 {trialKey} 키를 누르면 화면을 한 번 캡처해 글자를 읽습니다. 캡처한 화면은 저장하지 않습니다. 갈 수 있는 방을 2개 이상 읽으면 방 종류, 고난, 보상, 남은 명예를 함께 보고 추천합니다.
      </p>
      <p class="mt-1 text-[13px] text-muted">
        {view.patch} 버전 기준이며 {view.checked.replaceAll('-', '. ')}에 확인했습니다. 위험도는 직접 정한 기준이며 아직 시험 중입니다. 갈림길 뒤의 방은 비교하지 않으니 지도에서 직접 확인하세요.
      </p>
      {#if error}<p class="mt-2 text-negative" role="alert">{error}</p>{/if}
    </div>

    <section>
      <h2 class="title mb-2 text-[17px]">다음 방</h2>
      <SekhemaRooms {view} {trialKey} />
      {#if view.run.offered.length < 4}
        {const offered = $derived(view.run.offered)}
        <SekhemaPick known={view.known} action="직접 추가" onpick={(room) => save({ offered: [...offered, room] })} />
      {/if}
    </section>

    <section>
      <div class="mb-1 flex items-center gap-3">
        <h2 class="title text-[17px]">적용 중인 은혜와 고난</h2>
        <span class="ml-auto flex items-center gap-2 text-[13px]">
          {#if confirming}
            기록을 모두 지웁니다.
            <button class="btn" onclick={() => save({ offered: [], held: [], honour: 'much' })}>초기화</button>
            <button class="btn btn-quiet" onclick={() => (confirming = false)}>취소</button>
          {:else}
            <button class="btn" disabled={!view.run.held.length && !view.run.offered.length} onclick={() => (confirming = true)}>새 시련 시작</button>
          {/if}
        </span>
      </div>
      <p class="text-[13px] text-muted">들어간 방의 고난은 자동으로 기록합니다. 상인이나 성소에서 받은 것은 직접 추가해 주세요.</p>
      {#if held.length}
        <ul class="mt-2 border border-line bg-panel">
          {#each held as e (e.id)}
            <li class="flex items-center gap-3 border-t border-line px-4 py-2 first:border-0">
              <span class="flex-1">
                <span class={e.kind === '은혜' ? 'text-positive' : 'text-negative'}>{e.name}</span>
                <span class="block text-[13px] text-muted">{e.text}</span>
              </span>
              <button class="btn btn-quiet text-[13px]" aria-label="{e.name} 삭제" onclick={() => save({ held: view!.run.held.filter((h) => h !== e.id) })}>삭제</button>
            </li>
          {/each}
        </ul>
      {/if}
      <div class="mt-2 flex items-center gap-2 text-[13px]">
        <select class="field min-w-0 flex-1" aria-label="은혜 또는 고난" bind:value={chosen}>
          <option value="" disabled>은혜 또는 고난 고르기</option>
          {#each groups as [kind, all] (kind)}
            <optgroup label={kind}>
              {#each all.filter((e) => !view!.run.held.includes(e.id)) as e (e.id)}<option value={e.id}>{e.name}: {e.text}</option>{/each}
            </optgroup>
          {/each}
        </select>
        <button class="btn" disabled={!chosen} onclick={hold}>추가</button>
      </div>
    </section>

    <section class="text-[13px]">
      <h2 class="title mb-1 text-[17px]">비교 기준</h2>
      {#if view.traits.length}
        <p>{view.traits.join(', ')}</p>
      {:else}
        <p class="text-muted">
          착용 중인 장비 정보가 없습니다. <a class="text-accent underline underline-offset-4" href="/character/gear">착용 장비</a>를 등록하면 더 정확하게 비교합니다.
        </p>
      {/if}
    </section>
  </div>
{/if}
