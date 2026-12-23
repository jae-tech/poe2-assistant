<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { BuildCheck } from '#lib/bindings/BuildCheck.ts';
  import type { BuildView } from '#lib/bindings/BuildView.ts';
  import type { CharacterView } from '#lib/bindings/CharacterView.ts';
  import BuildSkills from '#lib/features/BuildSkills.svelte';
  import WantList from '#lib/features/WantList.svelte';

  let character = $state.raw<CharacterView | null>(null);
  let build = $state.raw<BuildView | null>(null);
  let check = $state.raw<BuildCheck | null>(null);
  let error = $state('');
  let confirming = $state(false);

  onMount(() =>
    live(async () => {
      [character, build] = await Promise.all([api.characterView(), api.buildView()]);
      // Takes seconds when Path of Building has to start.
      check = build && (await api.buildCheck());
    })
  );

  const level = $derived(character?.active?.stats.level ?? null);
  const entries = $derived(
    (build?.guides ?? []).map((guide, index) => ({
      guide,
      index,
      name: character?.slots.find((s) => s.slot === guide.slot)?.label ?? '',
      now: level !== null && guide.minLevel <= level && level <= guide.maxLevel
    }))
  );
  const now = $derived(entries.filter((e) => e.now));
  const later = $derived(entries.filter((e) => !e.now));

  async function run(work: () => Promise<void>) {
    error = '';
    try {
      await work();
    } catch (e) {
      error = String(e);
    }
  }

  async function pick(e: Event & { currentTarget: HTMLInputElement }) {
    const input = e.currentTarget;
    const file = input.files?.[0];
    if (file) await run(async () => api.importBuild(await file.text()));
    // The same file can be picked again after it changed.
    input.value = '';
  }
</script>

{#snippet picker(text: string)}
  <label class="btn {build ? '' : 'btn-main'} inline-block cursor-pointer focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-accent">
    {text}
    <input class="sr-only" type="file" accept=".build" onchange={pick} />
  </label>
{/snippet}

{#snippet entry(e: (typeof entries)[number])}
  <section class="border-t border-line px-4 py-3 first:border-0">
    <div class="mb-1.5 flex items-baseline gap-3">
      <h3 class="title text-[15px]">{e.name}</h3>
      <span class="text-[13px] text-muted">{e.guide.minLevel}~{e.guide.maxLevel}레벨</span>
    </div>
    <WantList
      guide={e.guide}
      wants={build!.wants}
      name={e.name}
      onchange={(ids) => run(() => api.saveWants(e.index, ids))}
    />
    <p class="mt-2 text-[13px] whitespace-pre-line text-muted">{e.guide.note}</p>
  </section>
{/snippet}

<div class="mx-auto max-w-[860px] p-6">
  <h1 class="title text-[22px]">빌드 파일</h1>
  <p class="mb-4 text-[13px] text-muted">
    게임의 빌드 플래너 파일(.build)을 불러오면 아이템이 빌드에 맞는지 평가합니다. 파일은 이 PC에만 저장됩니다.
  </p>
  {#if error}<p class="mb-3 text-negative" role="alert">{error}</p>{/if}
  {#if character && !character.active}
    <p>먼저 <a class="text-accent underline underline-offset-4" href="/character">캐릭터를 등록</a>해 주세요.</p>
  {:else if character && !build}
    {@render picker('빌드 파일 선택')}
  {:else if build}
    <section class="panel mb-6">
      <h2 class="title text-[17px]">{build.name}</h2>
      {#if build.author}<p class="text-[13px] text-muted">{build.author}</p>{/if}
      <div class="mt-2" role="status">
        {#if !check}
          <p class="text-muted">PoB2 계산을 준비하는 중입니다. 처음에는 몇 초 정도 걸립니다.</p>
        {:else if check.problem}
          <p class="text-negative">{check.problem}</p>
        {:else if check.skills.length}
          <p>피해를 계산하는 스킬: <strong>{check.skills.join(', ')}</strong></p>
        {:else}
          <p>주무기를 <a class="text-accent underline underline-offset-4" href="/character/gear">착용 장비</a>에 등록하면 스킬 피해도 비교할 수 있습니다.</p>
        {/if}
        {#if check?.unknown.length}
          <p class="text-[13px] text-negative">PoB2에서 인식하지 못한 패시브나 젬 {check.unknown.length}개를 계산에서 제외했습니다.</p>
        {/if}
      </div>
      <p class="mt-1 text-[13px] text-muted">
        빌드 파일에서 {level === null ? '' : `${level}레벨까지의 `}패시브와 보조 젬을 모두 적용했다고 가정하고 계산합니다.
      </p>
      <div class="mt-3 flex flex-wrap items-center gap-2">
        {@render picker('다른 파일 선택')}
        {#if confirming}
          <button class="btn" onclick={() => { confirming = false; void run(api.removeBuild); }}>수정한 옵션까지 모두 삭제</button>
          <button class="btn btn-quiet" onclick={() => (confirming = false)}>취소</button>
        {:else}
          <button class="btn btn-quiet" onclick={() => (confirming = true)}>빌드 파일 삭제</button>
        {/if}
      </div>
    </section>

    {#if level === null}
      <p class="mb-4">
        <a class="text-accent underline underline-offset-4" href="/character">캐릭터 레벨을 입력</a>하면 레벨에 맞는 스킬과 추천 옵션을 보여줍니다.
      </p>
    {/if}
    {#if build.skills.length}
      <div class="mb-6"><BuildSkills skills={build.skills} {level} /></div>
    {/if}
    {#if entries.length}
      <h2 class="title text-[17px]">부위별 추천 옵션</h2>
      <p class="mb-2 text-[13px] text-muted">빌드 파일의 메모에서 가져온 옵션입니다. 앞에 있을수록 중요하게 평가합니다. 잘못된 부분은 직접 수정해 주세요.</p>
    {/if}
    {#if now.length}
      <div class="border border-line bg-panel">{#each now as e (e.index)}{@render entry(e)}{/each}</div>
    {/if}
    {#if later.length}
      <details class="mt-4" open={!now.length}>
        <summary class="cursor-pointer">다른 레벨 구간 {later.length}개</summary>
        <div class="mt-2 border border-line bg-panel">{#each later as e (e.index)}{@render entry(e)}{/each}</div>
      </details>
    {/if}
  {/if}
</div>
