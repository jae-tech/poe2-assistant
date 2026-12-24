<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { BuildTypeInfo } from '#lib/bindings/BuildTypeInfo.ts';
  import type { CharacterStats } from '#lib/bindings/CharacterStats.ts';
  import type { CharacterView } from '#lib/bindings/CharacterView.ts';
  import { ascendancies } from '#lib/classes.ts';
  import AccountRead from '#lib/features/AccountRead.svelte';
  import Choice from '#lib/components/Choice.svelte';
  import { drafts } from '#lib/drafts.svelte.ts';
  import { blankProfile, calculatedFor, resistances } from '#lib/profile.ts';

  const numbers: [keyof CharacterStats, string][] = [
    ['level', '레벨'], ['strength', '힘'], ['dexterity', '민첩'], ['intelligence', '지능'],
    ['spirit', '정신력'], ['spiritReserved', '정신력 점유량']
  ];

  let view = $state.raw<CharacterView | null>(null);
  let types = $state<BuildTypeInfo[]>([]);
  let note = $state('');
  let error = $state('');
  let confirming = $state(false);

  const saved = $derived(view && (drafts.adding || !view.active ? blankProfile() : view.active));
  const id = $derived(saved?.id ?? 0);
  const form = $derived(drafts.get(id));
  const inGame = $derived(id !== 0 && saved?.name === view?.inGame);
  const calculated = $derived(id === 0 ? null : (view?.calculated ?? null));
  const changed = $derived(saved !== null && drafts.changed(saved));

  onMount(() => {
    api.buildTypes().then((t) => (types = t));
    return live(load);
  });

  async function load() {
    const next = await api.characterView();
    // Another character was chosen in the top bar.
    if (view && next.active?.id !== view.active?.id) drafts.adding = false;
    drafts.keep(next.profiles.map((p) => p.id));
    drafts.start(blankProfile());
    if (next.active) drafts.start(next.active);
    if (next.active && next.active.name === next.inGame) drafts.follow(next.active);
    view = next;
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    note = error = '';
    const from = id;
    try {
      const done = await api.saveProfile(drafts.value(from));
      drafts.reset(done);
      if (from === 0) drafts.reset(blankProfile());
      drafts.adding = false;
      await load();
      note = from === 0 ? '캐릭터를 등록했습니다.' : '저장했습니다.';
    } catch (err) {
      error = String(err);
    }
  }

  function show(adding: boolean) {
    drafts.adding = adding;
    note = error = '';
    confirming = false;
  }

  async function remove() {
    confirming = false;
    await api.deleteProfile(id);
  }
</script>

{#if form && saved}
{#key id}
<form class="mx-auto flex max-w-[760px] flex-col gap-6 p-6" onsubmit={save}>
  <header class="flex items-baseline gap-3">
    <h1 class="title text-[22px]">{id === 0 ? '새 캐릭터' : saved.name}</h1>
    {#if id !== 0}<button class="btn btn-quiet ml-auto" type="button" onclick={() => show(true)}>다른 캐릭터 추가</button>
    {:else if view?.active}<button class="btn btn-quiet ml-auto" type="button" onclick={() => show(false)}>{view.active.name} 보기</button>{/if}
  </header>
  <AccountRead />

  {#if inGame}
    <p class="text-[13px] text-muted">이름, 직업, 레벨은 자동으로 갱신됩니다. 능력치는 자동으로 불러올 수 없어 직접 입력해야 합니다.</p>
  {/if}
  <fieldset class="grid grid-cols-3 gap-3">
    <label class="label">이름<input class="field" maxlength="60" required readonly={inGame} bind:value={form.name} /></label>
    <Choice label="직업" disabled={inGame} options={Object.keys(ascendancies)} bind:value={form.className} />
    <Choice label="전직" options={ascendancies[form.className] ?? []} bind:value={form.ascendancy} />
    <label class="label">주력 스킬<input class="field" maxlength="60" bind:value={form.mainSkill} /></label>
    <label class="label">리그<input class="field" maxlength="60" bind:value={form.league} /></label>
    <label class="label">패치<input class="field" maxlength="60" bind:value={form.patch} /></label>
    <label class="label col-span-3">
      빌드 유형
      <select class="field" bind:value={form.buildType}>
        <option value={null}>선택 안 함</option>
        {#each types as t (t.id)}<option value={t.id}>{t.label}</option>{/each}
      </select>
      <span class="text-[12px]">아이템을 평가할 때 어떤 옵션을 중요하게 볼지 정합니다.</span>
    </label>
  </fieldset>

  <fieldset>
    <legend class="title mb-1 text-[15px]">능력치</legend>
    <p class="mb-3 text-[13px] text-muted">게임의 캐릭터 창에 표시된 값을 입력하세요. 필요한 값이 비어 있으면 '추가 정보 필요'로 표시됩니다.</p>
    <div class="grid grid-cols-3 gap-3">
      {#each numbers as [key, label] (key)}
        <label class="label">{label}<input class="field" type="number" min="0" readonly={inGame && key === 'level'} bind:value={form.stats[key]} /></label>
      {/each}
    </div>
  </fieldset>

  <fieldset>
    <legend class="title mb-1 text-[15px]">저항</legend>
    <p class="mb-3 text-[13px] text-muted">현재 저항을 비워 두면 계산값을 사용합니다. 직접 입력하면 입력한 값을 우선합니다.</p>
    <table class="w-full">
      <thead class="text-left text-[13px] text-muted">
        <tr><th class="w-24 pb-1 font-normal"></th><th class="pb-1 font-normal">현재 (%)</th><th class="w-24 pb-1 pl-3 font-normal">계산값 (%)</th><th class="pb-1 pl-3 font-normal">목표 (%)</th></tr>
      </thead>
      <tbody>
        {#each resistances as [key, label] (key)}
          {const known = $derived(calculatedFor(key, calculated))}
          <tr>
            <th class="text-left font-normal">{label}</th>
            <td class="py-1"><input class="field" type="number" aria-label="현재 {label} 저항" bind:value={form.stats[key]} /></td>
            <td class="py-1 pl-3">{known ?? '-'}</td>
            <td class="py-1 pl-3"><input class="field" type="number" aria-label="목표 {label} 저항" bind:value={form.targets[key]} /></td>
          </tr>
        {/each}
      </tbody>
    </table>
    {#if calculated?.resistances}
      <div class="mt-3 text-[13px] text-muted">
        <p>계산에 넣은 것: {calculated.sources.join(', ')}</p>
        <p>스킬과 플라스크의 효과는 넣지 않았고, 75%를 넘는 저항도 자르지 않고 표시합니다.</p>
        {#if calculated.notes.length}
          <p class="mt-2">게임과 다르다면 다음을 확인하세요.</p>
          <ul class="list-disc pl-5">
            {#each calculated.notes as line (line)}<li>{line}</li>{/each}
          </ul>
        {/if}
      </div>
    {:else if calculated}
      <p class="mt-3 text-[13px] text-muted">{calculated.notes.join(' ')}</p>
    {/if}
  </fieldset>

  {#if error}<p class="text-negative" role="alert">{error}</p>{/if}
  <div class="flex items-center gap-3">
    <button class="btn btn-main">{id === 0 ? '캐릭터 등록' : '저장'}</button>
    {#if changed}
      <button class="btn btn-quiet" type="button" onclick={() => drafts.reset(saved)}>변경 취소</button>
      <span class="text-[13px] text-accent" role="status">저장하지 않은 변경 사항이 있습니다.</span>
    {:else if note}<span class="text-[13px] text-muted" role="status">{note}</span>{/if}
    {#if id !== 0}
      <span class="ml-auto flex items-center gap-2 text-[13px]">
        {#if confirming}
          등록한 장비도 함께 삭제됩니다.
          <button class="btn" type="button" onclick={remove}>삭제</button>
          <button class="btn btn-quiet" type="button" onclick={() => (confirming = false)}>취소</button>
        {:else}
          <button class="btn btn-quiet" type="button" onclick={() => (confirming = true)}>캐릭터 삭제</button>
        {/if}
      </span>
    {/if}
  </div>
</form>
{/key}
{/if}
