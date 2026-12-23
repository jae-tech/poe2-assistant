<script lang="ts">
  import { untrack } from 'svelte';
  import type { Known } from '#lib/bindings/Known.ts';

  // One of the trial's modifiers at one of its steps.
  let {
    known,
    id = '',
    step = 1,
    action,
    wagers = true,
    onpick,
    oncancel
  }: {
    known: Known[];
    id?: string;
    step?: number;
    action: string;
    wagers?: boolean;
    onpick: (id: string, step: number) => void;
    oncancel?: () => void;
  } = $props();

  let chosen = $state(untrack(() => (id ? `${id}:${step}` : '')));
  const listed = $derived(known.filter((k) => wagers || !k.wager));

  function pick() {
    const [id = '', step] = chosen.split(':');
    onpick(id, Number(step));
    chosen = '';
  }
</script>

<div class="mt-2 flex flex-wrap items-center gap-2 text-[13px]">
  <select class="field min-w-0 flex-1" aria-label="선택지" bind:value={chosen}>
    <option value="" disabled>선택지 고르기</option>
    {#each listed as k (k.id)}
      {#each k.steps as label, i (i)}<option value="{k.id}:{i + 1}">{label}</option>{/each}
    {/each}
  </select>
  <button class="btn" disabled={!chosen} onclick={pick}>{action}</button>
  {#if oncancel}<button class="btn btn-quiet" onclick={oncancel}>취소</button>{/if}
</div>
