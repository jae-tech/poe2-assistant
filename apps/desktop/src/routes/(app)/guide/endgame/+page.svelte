<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { EndgameView } from '#lib/bindings/EndgameView.ts';

  let view = $state.raw<EndgameView | null>(null);
  let error = $state('');

  onMount(() => live(async () => (view = await api.endgameView())));

  const guide = $derived(view?.guide);
  const progress = $derived(view?.progress ?? null);
  // Everything up to the last step done counts as done.
  const done = $derived(guide?.steps.findIndex((s) => s.id === progress?.endgame) ?? -1);
  const next = $derived(guide?.steps[done + 1]);
  const orbs = $derived(view?.orbs);
  const price = (amount: number | undefined) => (amount === undefined ? '시세 없음' : `약 ${amount.toFixed(1)}엑잘`);

  async function reach(index: number) {
    if (!view || !guide || !progress) return;
    error = '';
    const changed = { ...progress, endgame: guide.steps[index]?.id ?? null };
    view = { ...view, progress: changed };
    try {
      await api.saveProgress(changed);
    } catch (e) {
      error = String(e);
      view = await api.endgameView();
    }
  }
</script>

{#if view && guide}
  <div class="mx-auto flex max-w-[860px] flex-col gap-6 p-6">
    <div>
      <h1 class="title text-[22px]">엔드게임</h1>
      <p class="text-[13px] text-muted">
        {guide.patch} 버전 기준이며 {guide.checked.replaceAll('-', '. ')}에 게임 자료와 공개 공략을 비교해 정리했습니다.
      </p>
      {#if !progress}
        <p class="mt-2">표시하려면 먼저 <a class="text-accent underline underline-offset-4" href="/character">캐릭터를 등록</a>하세요.</p>
      {/if}
      {#if error}<p class="mt-2 text-negative" role="alert">{error}</p>{/if}
    </div>

    <section class="plate">
      <h2 class="title text-[17px]">경로석에 바를 것</h2>
      <table class="mt-2 w-full text-left">
        <thead class="text-[13px] text-muted">
          <tr><th class="py-1 font-normal">경로석</th><th class="font-normal">바를 오브</th><th class="text-right font-normal">비용</th></tr>
        </thead>
        <tbody>
          <tr class="border-t border-line"><td class="py-2">흰색, 평소 사냥</td><td>진화 + 확장의 오브</td><td class="text-right">{price(orbs?.twoMods)}</td></tr>
          <tr class="border-t border-line"><td class="py-2">흰색이나 파란색, 서판 2개를 쓰거나 등급을 올릴 때</td><td>연금술의 오브</td><td class="text-right">{price(orbs?.alchemy)}</td></tr>
          <tr class="border-t border-line"><td class="py-2">파란색, 옵션 1개</td><td>확장의 오브</td><td class="text-right">{price(orbs?.augmentation)}</td></tr>
          <tr class="border-t border-line"><td class="py-2">노란색</td><td colspan="2">그대로 사용</td></tr>
        </tbody>
      </table>
      <p class="mt-2 text-[13px] text-muted">
        경로석을 게임에서 Ctrl+C로 복사하면 그 경로석에 맞는 답과 위험한 옵션을 알려 드립니다.
      </p>
    </section>

    <section>
      <h2 class="title text-[17px]">서판과 경로석 조합</h2>
      <div class="mt-2 grid grid-cols-2 gap-3">
        {#each guide.combos as c (c.goal)}
          <div class="border border-line bg-panel px-4 py-3">
            <h3 class="font-semibold text-accent">{c.goal}</h3>
            <dl class="mt-1 grid grid-cols-[auto_1fr] gap-x-3">
              <dt class="text-muted">경로석</dt><dd>{c.stone}</dd>
              <dt class="text-muted">서판</dt><dd>{c.tablets}</dd>
            </dl>
            <p class="mt-1 text-[13px] text-muted">{c.why}</p>
          </div>
        {/each}
      </div>
      <p class="mt-3 text-[13px]">{guide.tablet_tip}</p>
      <table class="mt-3 w-full max-w-[420px] text-left text-[13px]">
        <thead class="text-muted">
          <tr><th class="py-1 font-normal">경로석 옵션</th><th class="font-normal">부활</th><th class="font-normal">서판</th></tr>
        </thead>
        <tbody>
          {#each guide.stones as s (s.mods)}
            <tr class="border-t border-line"><td class="py-1.5">{s.mods}</td><td>{s.revives}</td><td>{s.tablets}</td></tr>
          {/each}
        </tbody>
      </table>
      <p class="mt-1 text-[13px] text-muted">공개 공략의 수치입니다. 지도를 열기 전에 게임에 표시된 횟수를 확인하세요.</p>
    </section>

    <section>
      <h2 class="title text-[17px]">진행 순서</h2>
      <p class="text-[13px] text-muted">마지막으로 끝낸 단계를 표시하면 앞 단계도 함께 표시됩니다. 다음 단계는 홈에도 나옵니다.</p>
      <ol class="mt-2 border border-line bg-panel">
        {#each guide.steps as s, i (s.id)}
          {const got = $derived(i <= done)}
          <li class="border-t border-line first:border-0 {s === next && progress ? 'bg-active' : ''}">
            <label class="flex cursor-pointer items-start gap-3 px-4 py-2.5 hover:bg-active">
              <input
                class="mt-1 accent-accent"
                type="checkbox"
                disabled={!progress}
                checked={got}
                onchange={(e) => reach(e.currentTarget.checked ? i : i - 1)}
              />
              <span class="min-w-0 flex-1 {got ? 'text-muted' : ''}">
                <span class="font-semibold">{s.goal}</span>
                {#each s.how as line, j (j)}<span class="block text-[13px] text-muted">{line}</span>{/each}
              </span>
              <span class="shrink-0 text-right text-[13px] text-muted">경로석 {s.tier}등급부터</span>
            </label>
          </li>
        {/each}
      </ol>
    </section>
  </div>
{/if}
