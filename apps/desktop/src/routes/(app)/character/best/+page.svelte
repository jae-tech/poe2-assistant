<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import { comparable, readable, reasons } from '#lib/best.ts';
  import type { BestModsView } from '#lib/bindings/BestModsView.ts';
  import type { CharacterView } from '#lib/bindings/CharacterView.ts';
  import type { EquipSlot } from '#lib/bindings/EquipSlot.ts';
  import type { RankedMod } from '#lib/bindings/RankedMod.ts';
  import { signed } from '#lib/format.ts';

  /** The rest does little, and a long list hides the good ones. */
  const SHOWN = 6;

  let character = $state.raw<CharacterView | null>(null);
  let selected = $state<EquipSlot>('mainHand');
  let view = $state.raw<BestModsView | null>(null);
  let shownSlot = $state<EquipSlot | null>(null);
  let error = $state('');
  let all = $state(false);
  let asked = 0;

  const slots = $derived(comparable(character?.slots ?? []));
  const current = $derived(slots.find((s) => s.slot === selected));
  const ready = $derived(shownSlot === selected);

  async function load() {
    const mine = ++asked;
    character = await api.characterView();
    if (!comparable(character.slots).some((s) => s.slot === selected)) selected = 'mainHand';
    const slot = selected;
    const worn = character.slots.find((s) => s.slot === slot)?.item;
    let found: BestModsView | null = null;
    let problem = '';
    if (character.active && worn) {
      try {
        found = await api.bestMods(slot);
      } catch (e) {
        problem = String(e);
      }
    }
    // Another slot may have been chosen in the meantime.
    if (mine !== asked) return;
    view = found;
    error = problem;
    shownSlot = slot;
  }

  function select(slot: EquipSlot) {
    selected = slot;
    all = false;
    void load();
  }

  onMount(() => live(() => void load()));
</script>

{#snippet row(m: RankedMod)}
  <li class="border-t border-line px-4 py-2 first:border-0">
    <div class="flex items-baseline justify-between gap-3">
      <div>{#each m.lines as line (line)}<p class="font-semibold">{readable(line)}</p>{/each}</div>
      {#if m.worn}<span class="shrink-0 text-[13px] text-positive">착용 중</span>{/if}
    </div>
    <p class="text-[13px] text-muted">{reasons(m).join(', ') || '생존이나 편의에 도움'}</p>
  </li>
{/snippet}

{#snippet ranking(title: string, list: RankedMod[])}
  <section class="min-w-0 flex-1">
    <h2 class="title mb-2 text-[17px]">{title}</h2>
    {#if list.length}
      <ol class="border border-line bg-panel">
        {#each all ? list : list.slice(0, SHOWN) as m (m.lines.join())}{@render row(m)}{/each}
      </ol>
    {:else}
      <p class="text-muted">도움이 되는 옵션이 없습니다.</p>
    {/if}
  </section>
{/snippet}

<div class="mx-auto flex max-w-[960px] flex-col gap-5 p-6">
  <div>
    <h1 class="title text-[22px]">부위별 최고 옵션</h1>
    <p class="text-[13px] text-muted">
      착용 중인 장비의 베이스에 옵션을 바꿔 붙여 보고, 내 빌드에 가장 도움이 되는 옵션과 조합을 찾습니다.
    </p>
  </div>
  {#if character && !character.active}
    <p>먼저 <a class="text-accent underline underline-offset-4" href="/character">캐릭터를 등록</a>해 주세요.</p>
  {:else if character}
    <div class="flex flex-wrap gap-1.5" role="group" aria-label="부위">
      {#each slots as s (s.slot)}
        <button
          class="btn aria-pressed:border-accent aria-pressed:text-accent {s.item ? '' : 'text-muted'}"
          aria-pressed={s.slot === selected}
          onclick={() => select(s.slot)}>{s.label}</button
        >
      {/each}
    </div>
    {#if !ready}
      <p role="status">옵션을 비교하는 중입니다. 처음에는 몇 초 걸립니다.</p>
    {:else if error}
      <p class="text-negative" role="alert">{error}</p>
    {:else if !current?.item}
      <p>
        <a class="text-accent underline underline-offset-4" href="/character/gear">착용 장비</a>에서 {current?.label} 장비를 등록하면 최고 옵션을 찾습니다.
      </p>
    {:else if !view}
      <p>
        <a class="text-accent underline underline-offset-4" href="/character">캐릭터 레벨</a>과
        <a class="text-accent underline underline-offset-4" href="/character/build">빌드 파일</a>을 등록해 주세요.
      </p>
    {:else}
      {const best = $derived(view.best)}
      {const have = $derived(best.set.filter((m) => m.worn).length)}
      <section class="plate">
        <h2 class="title text-[17px]">최고 조합</h2>
        <p class="mb-2 text-[13px] text-muted">
          {current.item.base}, 아이템 레벨 {view.level}, 접두어와 접미어 최대 3개씩.
          {#if best.setDamage !== null}착용 중인 장비보다 스킬 피해 {signed(best.setDamage * 100)}%.{/if}
          지금 장비에 있는 옵션 {have}개.
          {#if best.set.length < 6}나머지 자리에는 크게 도움이 되는 옵션이 없습니다.{/if}
        </p>
        <ul class="grid grid-cols-1 border border-line bg-panel min-[900px]:grid-cols-2 min-[900px]:[&>li:nth-child(2)]:border-t-0">
          {#each best.set as m (m.lines.join())}{@render row(m)}{/each}
        </ul>
      </section>
      {#if view.problem}<p class="text-negative" role="status">{view.problem} 이번에는 빌드 메모만으로 비교했습니다.</p>{/if}
      <div class="flex flex-wrap gap-5">
        {@render ranking('접두어 순위', best.prefixes)}
        {@render ranking('접미어 순위', best.suffixes)}
      </div>
      {#if Math.max(best.prefixes.length, best.suffixes.length) > SHOWN}
        <button class="btn self-start" onclick={() => (all = !all)}>{all ? '상위 옵션만 보기' : '모두 보기'}</button>
      {/if}
      <section class="text-[13px] text-muted">
        <h2 class="mb-1 text-text">계산 기준</h2>
        <ul class="list-disc pl-5">
          <li>스킬 피해는 그 옵션 하나만 붙였을 때 늘어나는 양입니다.</li>
          <li>순위는 스킬 피해와 빌드 메모의 옵션 순서로 정합니다. 무게는 검증 전 가설입니다.</li>
          <li>
            {#if view.resistancesKnown}저항은 목표까지 부족한 만큼만 셉니다.{:else}현재 저항을 몰라 부족한 저항을 구분하지 못했습니다.{/if}
          </li>
          <li>내 레벨에서 붙을 수 있는 가장 높은 등급의 중간 수치로 비교합니다. (게임 {view.patch} 자료)</li>
          <li>PoB2가 계산하지 못하는 옵션은 순위에 없을 수 있습니다.</li>
        </ul>
      </section>
    {/if}
  {/if}
</div>
