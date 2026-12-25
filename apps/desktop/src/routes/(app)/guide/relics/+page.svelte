<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { Altar } from '#lib/bindings/Altar.ts';
  import type { RelicsView } from '#lib/bindings/RelicsView.ts';

  let view = $state.raw<RelicsView | null>(null);
  let pasted = $state('');
  let note = $state<{ text: string; bad?: boolean } | null>(null);

  onMount(() => live(async () => (view = await api.relicsView())));

  const floors = ['없음', '1층', '2층', '3층', '4층'];
  const relics = $derived(view?.altar.relics ?? []);
  const placed = $derived(view?.plan.placed ?? []);
  const used = $derived(new Set(placed.map((p) => p.relic)));
  // The ones on the altar carry a number that the list repeats.
  const number = (relic: number) => placed.findIndex((p) => p.relic === relic) + 1;
  const isOpen = (x: number, y: number) => view!.plan.open.some(([a, b]) => a === x && b === y);
  const isBlocked = (x: number, y: number) => (x === 4 && y === 0) || (x === 0 && y === 3);

  async function run(work: () => Promise<string>) {
    try {
      const text = await work();
      note = text ? { text } : null;
    } catch (e) {
      note = { text: String(e), bad: true };
    }
  }
  const add = () =>
    run(async () => {
      const count = await api.addRelics(pasted);
      pasted = '';
      return `유물 ${count}개를 추가했습니다.`;
    });
  const save = (change: Partial<Altar>) =>
    run(async () => {
      await api.saveAltar({ ...view!.altar, ...change });
      return '';
    });
</script>

{#if view}
  <div class="mx-auto flex max-w-[860px] flex-col gap-6 p-6">
    <div>
      <h1 class="title text-[22px]">유물 조합</h1>
      <p class="text-[13px] text-muted">
        가진 유물을 등록하면 유물 제단에 함께 놓을 조합과 자리를 알려 드립니다. 명예 저항을 한도까지 채우는 것을 먼저 보고, 나머지 옵션은 시련을 끝까지 깨는 데 도움이 되는 순서로 봅니다. 옵션의 비중은 직접 정한 기준이며 아직 시험 중입니다.
      </p>
    </div>

    <section>
      <h2 class="title mb-2 text-[17px]">유물 등록</h2>
      <textarea
        class="field h-24 w-full text-[13px]"
        aria-label="복사한 유물"
        placeholder="게임에서 유물을 Ctrl+C로 복사해 붙여 넣으세요. 여러 개를 이어서 붙여도 됩니다."
        bind:value={pasted}
      ></textarea>
      <div class="mt-2 flex items-center gap-3">
        <button class="btn" disabled={!pasted.trim()} onclick={add}>추가</button>
        {#if note}<span class="text-[13px] {note.bad ? 'text-negative' : 'text-muted'}" role="status">{note.text}</span>{/if}
      </div>
      <fieldset class="mt-3 flex flex-wrap items-center gap-x-5 gap-y-1">
        <legend class="sr-only">완료한 시련 층</legend>
        <span class="text-muted" aria-hidden="true">완료한 시련 층</span>
        {#each floors as label, n (n)}
          <label class="flex items-center gap-1.5">
            <input class="accent-accent" type="radio" name="floors" checked={view.altar.floors === n} onchange={() => save({ floors: n })} />
            {label}
          </label>
        {/each}
      </fieldset>
      <p class="mt-1 text-[13px] text-muted">층을 완료할 때마다 제단의 칸이 열립니다. 지금은 {view.plan.open.length}칸입니다.</p>
    </section>

    <section>
      <h2 class="title mb-2 text-[17px]">추천 조합</h2>
      <div class="flex flex-wrap items-start gap-6">
        <div class="grid shrink-0 grid-cols-5 grid-rows-4 gap-1" style="width: 280px; height: 224px" role="img" aria-label="유물 제단 배치">
          {#each Array(20) as _, i (i)}
            {const [x, y] = $derived([i % 5, Math.floor(i / 5)])}
            {#if !isBlocked(x, y)}
              <div
                class="border {isOpen(x, y) ? 'border-line bg-panel' : 'border-dashed border-line opacity-40'}"
                style="grid-area: {y + 1} / {x + 1}"
              ></div>
            {/if}
          {/each}
          {#each placed as p (p.relic)}
            <div
              class="z-10 flex items-center justify-center border border-bronze bg-active text-[17px] font-semibold text-accent"
              style="grid-area: {p.y + 1} / {p.x + 1} / span {p.height} / span {p.width}"
              title={relics[p.relic]?.name}
            >
              {number(p.relic)}
            </div>
          {/each}
        </div>
        <div class="min-w-[260px] flex-1">
          {#if placed.length}
            <h3 class="font-semibold">함께 놓았을 때</h3>
            <ul>
              {#each view.plan.totals as t (t)}<li>· {t}</li>{/each}
            </ul>
          {:else}
            <p class="text-muted">{relics.length ? '지금 열린 칸에 놓을 유물이 없습니다.' : '등록한 유물이 없습니다.'}</p>
          {/if}
          {#each view.plan.notes as n (n)}<p class="mt-2 text-[13px] text-muted">{n}</p>{/each}
        </div>
      </div>
    </section>

    {#if relics.length}
      <section>
        <h2 class="title mb-2 text-[17px]">내 유물 {relics.length}개</h2>
        <ul class="border border-line bg-panel">
          {#each relics as r, i (i)}
            <li class="flex items-start gap-3 border-t border-line px-4 py-2 first:border-0">
              <span class="w-6 shrink-0 font-semibold text-accent">{used.has(i) ? number(i) : ''}</span>
              <span class="min-w-0 flex-1 {used.has(i) ? '' : 'text-muted'}">
                {r.name}
                {#each r.lines as l, k (k)}
                  <span class="block text-[13px]">{l}{#if r.unknown.includes(l)}<span class="text-accent">&nbsp;(모르는 옵션)</span>{/if}</span>
                {/each}
              </span>
              <button class="btn btn-quiet text-[13px]" aria-label="{r.name} 삭제" onclick={() => save({ relics: relics.filter((_, k) => k !== i) })}>삭제</button>
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  </div>
{/if}
