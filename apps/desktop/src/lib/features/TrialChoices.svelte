<script lang="ts">
  import { api } from '#lib/api.ts';
  import type { Offered } from '#lib/bindings/Offered.ts';
  import type { TrialView } from '#lib/bindings/TrialView.ts';
  import { riskLabel, riskTone } from '#lib/labels.ts';
  import TrialPick from './TrialPick.svelte';

  let { view, trialKey = '' }: { view: TrialView; trialKey?: string } = $props();
  let error = $state('');
  let editing = $state<number | null>(null);

  const offers = $derived(view.verdict.offers);
  const missing = $derived(3 - offers.length);

  async function run(work: Promise<void>) {
    error = '';
    editing = null;
    try {
      await work;
    } catch (e) {
      error = String(e);
    }
  }
  const save = (offered: Offered[]) => run(api.saveTrial({ ...view.run, offered }));
  const change = (index: number, id: string, step: number) =>
    // The same choice twice cannot be on offer.
    save(view.run.offered.map((o, i) => (i === index ? { id, step, sure: true } : o)).filter((o, i) => i === index || o.id !== id));
</script>

<div class="flex flex-col gap-3">
  <div>
    <p class="title text-[17px] {offers.some((o) => o.best) ? 'text-positive' : ''}" role="status">{view.verdict.headline}</p>
    {#if missing > 0}
      <p class="text-[13px] text-muted">
        {offers.length ? '나머지' : '게임의'} 선택지에 마우스를 올려 설명이 보일 때 {trialKey || '선택지 읽기'} 키를 누르세요.
      </p>
    {/if}
    {#if error}<p class="text-[13px] text-negative" role="alert">{error}</p>{/if}
  </div>
  {#each offers as o, i (o.id)}
    <section class="border bg-panel p-3 {o.best ? 'border-positive' : 'border-line'}" aria-label={o.label}>
      <div class="flex items-baseline gap-3">
        <h3 class="font-semibold">{o.label}</h3>
        <span class="ml-auto shrink-0 text-[13px] {o.risk ? riskTone[o.risk] : 'text-muted'}">
          {o.risk ? `위험 ${riskLabel[o.risk]}` : '비교 안 함'}
        </span>
      </div>
      <p class="text-[13px] whitespace-pre-line text-muted">{o.text}</p>
      {#if !o.sure}<p class="mt-1 text-[13px] text-accent">글자를 정확히 읽지 못했습니다. 게임 화면과 같은지 확인해 주세요.</p>{/if}
      <ul class="mt-1.5 text-[13px]">
        {#each o.reasons as r (r)}<li>· {r}</li>{/each}
      </ul>
      {#if editing === i}
        <TrialPick
          known={view.known}
          id={o.id}
          step={o.step}
          action="수정"
          onpick={(id, step) => change(i, id, step)}
          oncancel={() => (editing = null)}
        />
      {:else}
        <div class="mt-2 flex flex-wrap gap-2 text-[13px]">
          {#if o.sure}
            <button class="btn" onclick={() => run(api.chooseTrial(i))}>이 선택지를 고름</button>
          {:else}
            <button class="btn" onclick={() => change(i, o.id, o.step)}>맞음</button>
          {/if}
          <button class="btn btn-quiet" aria-label="{o.label} 수정" onclick={() => (editing = i)}>수정</button>
          <button class="btn btn-quiet" aria-label="{o.label} 삭제" onclick={() => save(view.run.offered.filter((_, k) => k !== i))}>삭제</button>
        </div>
      {/if}
    </section>
  {/each}
</div>
