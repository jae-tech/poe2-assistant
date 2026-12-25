<script lang="ts">
  import { api } from '#lib/api.ts';
  import type { Honour } from '#lib/bindings/Honour.ts';
  import type { SekhemaRoom } from '#lib/bindings/SekhemaRoom.ts';
  import type { SekhemaRun } from '#lib/bindings/SekhemaRun.ts';
  import type { SekhemaView } from '#lib/bindings/SekhemaView.ts';
  import { riskLabel, riskTone } from '#lib/labels.ts';
  import SekhemaPick from './SekhemaPick.svelte';

  let { view, trialKey = '' }: { view: SekhemaView; trialKey?: string } = $props();
  let error = $state('');
  let editing = $state<number | null>(null);

  const rooms = $derived(view.verdict.rooms);
  const honours: [Honour, string][] = [
    ['much', '넉넉함'],
    ['some', '절반쯤'],
    ['little', '부족함']
  ];

  async function run(work: Promise<void>) {
    error = '';
    editing = null;
    try {
      await work;
    } catch (e) {
      error = String(e);
    }
  }
  const save = (change: Partial<SekhemaRun>) => run(api.saveSekhema({ ...view.run, ...change }));
  const change = (index: number, room: Partial<SekhemaRoom>) =>
    save({ offered: view.run.offered.map((o, i) => (i === index ? { ...o, ...room } : o)) });
</script>

<div class="flex flex-col gap-3">
  <div>
    <p class="title text-[17px] {rooms.some((r) => r.best) ? 'text-positive' : ''}" role="status">{view.verdict.headline}</p>
    <p class="text-[13px] text-muted">
      시련 지도에서 {rooms.length ? '다른 방' : '다음 방'}에 마우스를 올려 설명이 보일 때 {trialKey || '선택지 읽기'} 키를 누르세요.
    </p>
    {#if error}<p class="text-[13px] text-negative" role="alert">{error}</p>{/if}
  </div>
  <fieldset class="flex flex-wrap items-center gap-x-3 gap-y-1 text-[13px]">
    <legend class="sr-only">남은 명예</legend>
    <span class="text-muted" aria-hidden="true">남은 명예</span>
    {#each honours as [honour, label] (honour)}
      <label class="flex items-center gap-1.5">
        <input class="accent-accent" type="radio" name="honour" checked={view.run.honour === honour} onchange={() => save({ honour })} />
        {label}
      </label>
    {/each}
  </fieldset>
  {#each rooms as r, i (i)}
    <section class="border bg-panel p-3 {r.best ? 'border-positive' : 'border-line'}" aria-label={r.label}>
      <div class="flex items-baseline gap-3">
        <h3 class="font-semibold">{r.label}{#if r.reward}<span class="font-normal text-muted">, {r.reward}</span>{/if}</h3>
        <span class="ml-auto shrink-0 text-[13px] {riskTone[r.risk]}">위험 {riskLabel[r.risk]}</span>
      </div>
      {#if r.affliction}<p class="text-[13px] text-muted">고난: {r.affliction}{#if r.afflictionText}&nbsp;({r.afflictionText}){/if}</p>{/if}
      {#if !r.sure}<p class="mt-1 text-[13px] text-accent">글자를 정확히 읽지 못했습니다. 게임 화면과 같은지 확인해 주세요.</p>{/if}
      <ul class="mt-1.5 text-[13px]">
        {#each r.reasons as reason (reason)}<li>· {reason}</li>{/each}
      </ul>
      {#if editing === i}
        <SekhemaPick known={view.known} room={view.run.offered[i]} action="수정" onpick={(room) => change(i, room)} oncancel={() => (editing = null)} />
      {:else}
        <div class="mt-2 flex flex-wrap gap-2 text-[13px]">
          {#if r.sure}
            <button class="btn" onclick={() => run(api.chooseSekhema(i))}>이 방에 들어감</button>
          {:else}
            <button class="btn" onclick={() => change(i, { sure: true })}>맞음</button>
          {/if}
          <button class="btn btn-quiet" aria-label="{r.label} 수정" onclick={() => (editing = i)}>수정</button>
          <button class="btn btn-quiet" aria-label="{r.label} 삭제" onclick={() => save({ offered: view.run.offered.filter((_, k) => k !== i) })}>삭제</button>
        </div>
      {/if}
    </section>
  {/each}
</div>
