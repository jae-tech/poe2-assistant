<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { page } from '$app/state';
  import { api, live } from '#lib/api.ts';
  import type { ListedItem } from '#lib/bindings/ListedItem.ts';
  import SectionNav from '#lib/components/SectionNav.svelte';
  import ItemReport from '#lib/features/ItemReport.svelte';
  import PasteItem from '#lib/features/PasteItem.svelte';
  import { actionTone, itemLinks } from '#lib/labels.ts';

  let recent = $state<ListedItem[]>([]);
  let saved = $state<ListedItem[]>([]);
  let league = $state('');
  let loaded = $state(false);

  onMount(() =>
    live(async () => {
      const [r, s, c] = await Promise.all([api.recentItems(), api.savedItems(), api.characterView()]);
      recent = r;
      saved = s;
      league = c.active?.league ?? '';
      loaded = true;
    })
  );

  const key = $derived(page.url.searchParams.get('key'));
  const pasting = $derived(page.url.searchParams.has('paste'));
  const all = $derived([...recent, ...saved]);
  const current = $derived(pasting ? null : (all.find((i) => i.analysis.itemKey === key) ?? all[0] ?? null));
  const savedEntry = $derived(saved.find((s) => s.analysis.itemKey === current?.analysis.itemKey) ?? null);
  const open = (itemKey: string) => goto(`/items?key=${encodeURIComponent(itemKey)}`);
</script>

{#snippet list(title: string, items: ListedItem[], none: string)}
  <h3 class="px-4 pt-3 pb-1 text-[12px] text-muted">{title}</h3>
  {#each items as { analysis: a } (a.itemKey)}
    <a
      href="/items?key={encodeURIComponent(a.itemKey)}"
      aria-current={current?.analysis.itemKey === a.itemKey ? 'true' : undefined}
      class="block px-4 py-1.5 hover:bg-active aria-[current]:bg-active"
    >
      <span class="block truncate rarity-{a.item.rarity}">{a.item.name ?? a.item.base}</span>
      <span class="block truncate text-[12px] {actionTone[a.advice.action]}">{a.advice.label}</span>
    </a>
  {:else}
    <p class="px-4 text-[13px] text-muted">{none}</p>
  {/each}
{/snippet}

<SectionNav label="아이템" links={itemLinks}>
  <a class="btn mx-4 text-center" href="/items?paste">아이템 붙여넣기</a>
  {@render list('최근 분석 (앱을 종료하면 사라짐)', recent, '분석한 아이템이 없습니다.')}
  {@render list('저장한 아이템', saved, '저장한 아이템이 없습니다.')}
</SectionNav>

<main class="min-w-0 flex-1 overflow-y-auto">
  {#if current}
    <ItemReport data={current.analysis} {league} saved={savedEntry !== null} />
    {#if savedEntry}
      <div class="mx-auto max-w-[1080px] px-6 pb-6">
        <button class="btn btn-quiet" onclick={() => api.deleteSavedItem(savedEntry.id!)}>저장 목록에서 삭제</button>
      </div>
    {/if}
  {:else if loaded}
    <div class="mx-auto max-w-[680px] p-6">
      <h1 class="title mb-3 text-[22px]">아이템 분석</h1>
      <PasteItem ondone={(a) => open(a.itemKey)} />
    </div>
  {/if}
</main>
