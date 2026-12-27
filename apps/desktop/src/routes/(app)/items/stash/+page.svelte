<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { api, live } from '#lib/api.ts';
  import type { Analysis } from '#lib/bindings/Analysis.ts';
  import type { ListedItem } from '#lib/bindings/ListedItem.ts';
  import type { StashSearch } from '#lib/bindings/StashSearch.ts';
  import WholeStash from '#lib/features/WholeStash.svelte';
  import SectionNav from '#lib/components/SectionNav.svelte';
  import { price } from '#lib/format.ts';
  import { actionTone, demandTone, itemLinks } from '#lib/labels.ts';
  import { byDemand } from '#lib/stash.ts';

  let searches = $state.raw<StashSearch[]>([]);
  let copied = $state.raw<ListedItem[]>([]);
  let readsCopies = $state(true);
  let last = $state('');
  let error = $state('');

  onMount(() => {
    api.stashSearches().then((s) => (searches = s));
    return live(async () => {
      const [items, settings] = await Promise.all([api.copiedItems(), api.settingsView()]);
      copied = items;
      // Either setting lets the app read what is copied in the game.
      readsCopies = settings.settings.copyHint || settings.settings.copyPrice;
    });
  });

  const items = $derived(byDemand(copied));
  const worth = $derived(copied.filter((i) => i.analysis.resale?.demand === 'high').length);
  const name = (s: StashSearch, i: number) => (s.texts.length > 1 ? `${s.label} ${i + 1}` : s.label);

  async function run(work: () => Promise<unknown>) {
    error = '';
    try {
      await work();
    } catch (e) {
      error = String(e);
    }
  }
  const copy = (text: string, label: string) =>
    run(async () => {
      await api.copySearch(text);
      last = label;
    });
  const open = (a: Analysis) =>
    run(async () => {
      await api.analyzeText(a.item.raw);
      await goto(`/items?key=${encodeURIComponent(a.itemKey)}`);
    });
</script>

<SectionNav label="아이템" links={itemLinks} />

<main class="min-w-0 flex-1 overflow-y-auto">
  <div class="mx-auto flex max-w-[860px] flex-col gap-6 p-6">
    <div>
      <h1 class="title text-[22px]">창고 정리</h1>
      <p class="text-[13px] text-muted">
        버튼 한 번으로 공개한 창고 탭의 아이템을 모두 불러와 팔 만한 것부터 보여줍니다.
      </p>
    </div>

    <WholeStash {open} />

    <details class="border-t border-line pt-4">
    <summary class="title cursor-pointer text-[17px]">탭을 공개하지 않고 찾기</summary>
    <div class="mt-4 flex flex-col gap-6">
    <section>
      <h2 class="title mb-2 text-[17px]">1. 창고에서 후보 찾기</h2>
      <p class="mb-3 text-[13px]">
        부위를 누르면 검색어가 복사됩니다. 게임 창고의 검색창에 붙여넣으면 후보가 강조됩니다. 번호가 있는 부위는 검색어를 나눈 것이니 차례로 모두 검색하세요.
      </p>
      <div class="flex flex-wrap gap-2">
        {#each searches as s (s.label)}
          {#each s.texts as text, i (i)}
            <button class="btn text-[13px] aria-pressed:border-accent aria-pressed:text-accent" aria-pressed={last === name(s, i)} onclick={() => copy(text, name(s, i))}>{name(s, i)}</button>
          {/each}
        {/each}
      </div>
      <p class="mt-2 min-h-5 text-[13px] {error ? 'text-negative' : 'text-accent'}" role="status">
        {error || (last && `${last} 검색어를 복사했습니다. 창고 검색창에 붙여넣으세요.`)}
      </p>
      <p class="mt-1 text-[12px] text-muted">
        한국어 게임에서만 됩니다. 옵션 하나가 기준을 넘으면 강조하므로, 팔 만한지는 복사해서 확인하세요. 주얼과 고유 아이템은 강조하지 않습니다.
      </p>
    </section>

    <section>
      <div class="mb-2 flex items-baseline gap-3">
        <h2 class="title text-[17px]">2. 복사한 아이템</h2>
        {#if items.length}
          <span class="text-[13px] text-muted">{items.length}개 중 팔아 볼 만함 {worth}개</span>
          <button class="btn btn-quiet ml-auto text-[13px]" onclick={() => run(api.clearCopiedItems)}>목록 비우기</button>
        {/if}
      </div>
      {#if !readsCopies}
        <p class="mb-2 text-[13px] text-accent">
          <a class="underline underline-offset-4" href="/settings">설정</a>에서 '복사하면 마우스 옆에 바로 표시'와 '복사한 아이템 정보에 시세 추가'가 모두 꺼져 있어, 오버레이를 연 동안 복사한 것만 목록에 쌓입니다.
        </p>
      {/if}
      {#if items.length}
        <ul class="border border-line bg-panel">
          {#each items as { analysis: a } (a.itemKey)}
            <li class="border-t border-line first:border-0">
              <button class="grid w-full grid-cols-[112px_1fr_auto] items-baseline gap-3 px-4 py-2 text-left hover:bg-active" onclick={() => open(a)}>
                {#if a.resale}
                  <strong class={demandTone[a.resale.demand]}>{a.resale.label}</strong>
                {:else if a.global}
                  <strong class="text-accent">{price(a.global)}</strong>
                {:else}
                  <span class="text-muted">시세 없음</span>
                {/if}
                <span class="min-w-0">
                  <span class="title rarity-{a.item.rarity}">{a.item.name ?? a.item.base}</span>
                  {#if a.item.name}<span class="ml-2 text-[13px] text-muted">{a.item.base}</span>{/if}
                  <span class="block text-[13px] text-muted">{a.resale?.found.join(', ') || a.resale?.reason || ''}</span>
                </span>
                <span class="text-[13px] {actionTone[a.advice.action]}">{a.advice.label}</span>
              </button>
            </li>
          {/each}
        </ul>
        <p class="mt-2 text-[12px] text-muted">왼쪽은 판매 가치나 시세, 오른쪽은 내 캐릭터 기준 추천입니다. 복사한 때의 판단이며, 앱을 종료하면 목록이 사라집니다.</p>
      {:else}
        <p class="text-[13px] text-muted">게임에서 아이템에 마우스를 올리고 Ctrl+C를 누르면 여기에 차례로 쌓입니다.</p>
      {/if}
    </section>
    </div>
    </details>
  </div>
</main>
