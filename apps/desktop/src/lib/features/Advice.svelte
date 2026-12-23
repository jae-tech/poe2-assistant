<script lang="ts">
  import type { Analysis } from '#lib/bindings/Analysis.ts';
  import { actionTone } from '#lib/labels.ts';

  let { data }: { data: Analysis } = $props();
</script>

<section class="plate" aria-label="추천">
  <strong class="title block text-[26px] leading-tight {actionTone[data.advice.action]}">{data.advice.label}</strong>
  <ul class="mt-1.5 space-y-0.5">
    {#each data.advice.reasons as r (r)}<li>{r}</li>{/each}
  </ul>
  {#if data.advice.losses.length}
    <p class="mt-0.5 text-negative">나빠지는 점: {data.advice.losses.join(', ')}</p>
  {/if}
</section>
