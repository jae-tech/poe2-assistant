<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { Analysis } from '#lib/bindings/Analysis.ts';
  import type { StashItem } from '#lib/bindings/StashItem.ts';
  import type { StashView } from '#lib/bindings/StashView.ts';
  import { price } from '#lib/format.ts';
  import { demandTone } from '#lib/labels.ts';
  import { sortStash } from '#lib/stash.ts';

  let { open }: { open: (a: Analysis) => void } = $props();

  let view = $state.raw<StashView | null>(null);
  let account = $state('');
  let key = $state('');
  let error = $state('');

  onMount(() => {
    api.settingsView().then((s) => (key = s.settings.hotkeys.stash));
    return live(async () => {
      const first = !view;
      view = await api.stashView();
      if (first || !account) account = view.account;
    }, 'stash-changed');
  });

  const when = new Intl.DateTimeFormat('ko', { dateStyle: 'medium', timeStyle: 'short' });
  const sorted = $derived(sortStash(view?.items ?? []));

  async function run(work: () => Promise<unknown>) {
    error = '';
    try {
      await work();
    } catch (e) {
      error = String(e);
    }
  }
  function start(e: SubmitEvent) {
    e.preventDefault();
    void run(() => api.readStash(account));
  }
</script>

{#snippet list(items: StashItem[])}
  <ul class="border border-line bg-panel">
    {#each items as { id, tab, count, analysis: a } (id)}
      <li class="border-t border-line first:border-0">
        <button class="grid w-full grid-cols-[136px_1fr_auto] items-baseline gap-3 px-4 py-2 text-left hover:bg-active" onclick={() => open(a)}>
          {#if a.resale}
            <strong class={demandTone[a.resale.demand]}>{a.resale.label}</strong>
          {:else if a.global}
            <strong class="text-accent">{count > 1 ? '개당 ' : ''}{price(a.global)}</strong>
          {:else}
            <span class="text-muted">시세 없음</span>
          {/if}
          <span class="min-w-0">
            <span class="title rarity-{a.item.rarity}">{a.item.name ?? a.item.base}</span>
            {#if count > 1}<span class="ml-1">{count}개</span>{/if}
            {#if a.item.name}<span class="ml-2 text-[13px] text-muted">{a.item.base}</span>{/if}
            <span class="block text-[13px] text-muted">{a.resale?.found.join(', ') || a.resale?.reason || ''}</span>
          </span>
          {#if tab}<span class="max-w-32 truncate text-[13px] text-muted" title="창고 탭">{tab}</span>{/if}
        </button>
      </li>
    {/each}
  </ul>
{/snippet}

{#if view}
  <section class="flex flex-col gap-3">
    <form class="flex flex-wrap items-end gap-3" onsubmit={start}>
      <label class="flex flex-col gap-1 text-[13px] text-muted">
        계정 이름
        <input class="field w-56" placeholder="이름#1234" autocomplete="off" spellcheck="false" bind:value={account} disabled={view.reading} />
      </label>
      {#if view.reading}
        {#if view.waits}<button class="btn" type="button" onclick={() => run(api.showStash)}>창 보기</button>{/if}
        <button class="btn btn-quiet" type="button" onclick={() => run(api.cancelStash)}>취소</button>
      {:else}
        <button class="btn btn-main" type="submit">창고 전체 분석</button>
      {/if}
      {#if key}<span class="pb-2 text-[13px] text-muted">게임에서는 {key}</span>{/if}
    </form>
    {#if view.progress}<p class="text-[13px] text-accent" role="status">{view.progress}</p>{/if}
    {#if view.notice}<p class="text-[13px] text-accent" role="status">{view.notice}</p>{/if}
    {#if error}<p class="text-[13px] text-negative" role="alert">{error}</p>{/if}

    {#if !view.items.length}
      <ol class="list-decimal pl-5 text-[13px]">
        <li>게임 창고에서 탭을 우클릭해 <strong>공개</strong>로 바꾸세요. 가격은 적지 않아도 됩니다.</li>
        <li>거래소에 올라오도록 몇 분 기다리세요.</li>
        <li>계정 이름을 # 뒤의 숫자까지 입력하고 <strong>창고 전체 분석</strong>을 누르세요.</li>
      </ol>
    {/if}
    <p class="text-[12px] text-muted">
      공개한 탭의 아이템만 불러옵니다. 공개한 동안에는 다른 사람도 거래소에서 볼 수 있으니, 분석한 뒤 공개를 꺼도 됩니다. GGG가 공식 지원하는 방법이 아니어서 약관 위반 위험이 있습니다.
    </p>
  </section>

  {#if view.items.length && view.readAt}
    <section class="flex flex-col gap-5">
      <p class="text-[13px] text-muted">
        {when.format(view.readAt * 1000)}, {view.league}, 거래소에 있는 {view.total}개를 분석했습니다.
        {#if view.incomplete}<span class="text-accent">너무 많아 일부는 불러오지 못했습니다. 탭을 나눠 공개하고 다시 분석하세요.</span>{/if}
      </p>
      <div>
        <h2 class="title mb-2 text-[17px]">팔아 볼 만한 장비 {sorted.sell.length}개</h2>
        {#if sorted.sell.length}{@render list(sorted.sell)}{:else}<p class="text-[13px] text-muted">팔 만한 희귀 장비가 없습니다.</p>{/if}
      </div>
      {#if sorted.priced.length}
        <div>
          <h2 class="title mb-2 text-[17px]">시세가 있는 아이템 {sorted.priced.length}종</h2>
          {@render list(sorted.priced)}
        </div>
      {/if}
      {#if sorted.rest.length}
        <details>
          <summary class="title mb-2 cursor-pointer text-[17px]">나머지 {sorted.rest.length}개</summary>
          {@render list(sorted.rest)}
        </details>
      {/if}
      <p class="text-[12px] text-muted">아이템을 누르면 내 캐릭터와 빌드에 맞는지까지 분석합니다. 앱을 종료하면 목록이 사라집니다.</p>
    </section>
  {/if}
{/if}
