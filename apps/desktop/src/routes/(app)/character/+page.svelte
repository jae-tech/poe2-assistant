<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { BuildTypeInfo } from '#lib/bindings/BuildTypeInfo.ts';
  import type { CharacterStats } from '#lib/bindings/CharacterStats.ts';
  import type { CharacterView } from '#lib/bindings/CharacterView.ts';
  import type { Profile } from '#lib/bindings/Profile.ts';
  import type { Targets } from '#lib/bindings/Targets.ts';
  import { entered } from '#lib/format.ts';

  const blank = (): Profile => ({
    id: 0,
    name: '',
    className: '',
    ascendancy: '',
    league: '',
    patch: '',
    mainSkill: '',
    buildType: null,
    stats: {
      level: null, strength: null, dexterity: null, intelligence: null, spirit: null, spiritReserved: null,
      fireResistance: null, coldResistance: null, lightningResistance: null, chaosResistance: null
    },
    targets: { fireResistance: 75, coldResistance: 75, lightningResistance: 75, chaosResistance: null }
  });

  const texts = [
    ['name', '이름'], ['className', '직업'], ['ascendancy', '전직'],
    ['mainSkill', '주력 스킬'], ['league', '리그'], ['patch', '패치']
  ] as const;
  const numbers: [keyof CharacterStats, string][] = [
    ['level', '레벨'], ['strength', '힘'], ['dexterity', '민첩'], ['intelligence', '지능'],
    ['spirit', '정신력'], ['spiritReserved', '정신력 점유량']
  ];
  const resistances: [keyof Targets, string][] = [
    ['fireResistance', '화염'], ['coldResistance', '냉기'], ['lightningResistance', '번개'], ['chaosResistance', '카오스']
  ];

  let view = $state<CharacterView | null>(null);
  let types = $state<BuildTypeInfo[]>([]);
  let form = $state<Profile>(blank());
  let note = $state('');
  let error = $state('');
  let confirming = $state(false);

  onMount(() => {
    api.buildTypes().then((t) => (types = t));
    return live(async () => {
      view = await api.characterView();
      // Switching characters replaces the form; other changes keep what is typed.
      if (view.active && form.id !== view.active.id && !(form.id === 0 && form.name)) form = view.active;
    });
  });

  async function save(e: SubmitEvent) {
    e.preventDefault();
    note = error = '';
    const clean = <T extends object>(o: T) =>
      Object.fromEntries(Object.entries(o).map(([k, v]) => [k, entered(v)])) as T;
    try {
      const isNew = form.id === 0;
      form = await api.saveProfile({ ...$state.snapshot(form), stats: clean(form.stats), targets: clean(form.targets) });
      note = isNew ? '캐릭터를 등록했습니다.' : '저장했습니다.';
    } catch (err) {
      error = String(err);
    }
  }

  function startNew() {
    form = blank();
    note = error = '';
  }

  async function remove() {
    const id = form.id;
    confirming = false;
    form = blank();
    await api.deleteProfile(id);
  }
</script>

<form class="mx-auto flex max-w-[760px] flex-col gap-6 p-6" onsubmit={save}>
  <header class="flex items-baseline gap-3">
    <h1 class="title text-[22px]">{form.id === 0 ? '새 캐릭터' : form.name}</h1>
    {#if form.id !== 0}<button class="btn btn-quiet ml-auto" type="button" onclick={startNew}>다른 캐릭터 추가</button>{/if}
  </header>

  <fieldset class="grid grid-cols-3 gap-3">
    {#each texts as [key, label] (key)}
      <label class="label">{label}<input class="field" maxlength="60" required={key === 'name'} bind:value={form[key]} /></label>
    {/each}
    <label class="label col-span-3">
      빌드 유형
      <select class="field" bind:value={form.buildType}>
        <option value={null}>정하지 않음</option>
        {#each types as t (t.id)}<option value={t.id}>{t.label}</option>{/each}
      </select>
      <span class="text-[12px]">어떤 옵션을 좋게 볼지 정합니다.</span>
    </label>
  </fieldset>

  <fieldset>
    <legend class="title mb-1 text-[15px]">능력치</legend>
    <p class="mb-3 text-[13px] text-muted">게임 캐릭터 창에 보이는 값을 적어 주세요. 비워 둔 값은 추측하지 않고 '추가 정보 필요'로 표시합니다.</p>
    <div class="grid grid-cols-3 gap-3">
      {#each numbers as [key, label] (key)}
        <label class="label">{label}<input class="field" type="number" min="0" bind:value={form.stats[key]} /></label>
      {/each}
    </div>
  </fieldset>

  <fieldset>
    <legend class="title mb-2 text-[15px]">저항</legend>
    <table class="w-full">
      <thead class="text-left text-[13px] text-muted">
        <tr><th class="w-24 pb-1 font-normal"></th><th class="pb-1 font-normal">지금 (%)</th><th class="pb-1 pl-3 font-normal">목표 (%)</th></tr>
      </thead>
      <tbody>
        {#each resistances as [key, label] (key)}
          <tr>
            <th class="text-left font-normal">{label}</th>
            <td class="py-1"><input class="field" type="number" aria-label="{label} 저항 지금" bind:value={form.stats[key]} /></td>
            <td class="py-1 pl-3"><input class="field" type="number" aria-label="{label} 저항 목표" bind:value={form.targets[key]} /></td>
          </tr>
        {/each}
      </tbody>
    </table>
  </fieldset>

  {#if error}<p class="text-negative" role="alert">{error}</p>{/if}
  <div class="flex items-center gap-3">
    <button class="btn btn-main">{form.id === 0 ? '캐릭터 등록' : '저장'}</button>
    {#if note}<span class="text-[13px] text-muted" role="status">{note}</span>{/if}
    {#if form.id !== 0}
      <span class="ml-auto flex items-center gap-2 text-[13px]">
        {#if confirming}
          장비 등록까지 함께 지워집니다.
          <button class="btn" type="button" onclick={remove}>지우기</button>
          <button class="btn btn-quiet" type="button" onclick={() => (confirming = false)}>취소</button>
        {:else}
          <button class="btn btn-quiet" type="button" onclick={() => (confirming = true)}>캐릭터 지우기</button>
        {/if}
      </span>
    {/if}
  </div>
</form>
