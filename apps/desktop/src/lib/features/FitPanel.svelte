<script lang="ts">
  import type { BuildFitResult } from '#lib/bindings/BuildFitResult.ts';
  import type { ItemClass } from '#lib/bindings/ItemClass.ts';
  import { outlookText } from '#lib/labels.ts';

  let { fit, itemClass }: { fit: BuildFitResult; itemClass: ItemClass } = $props();

  const best = $derived(fit.slots[0]);
  const wear = { yes: '착용 가능', no: '지금은 착용 불가', unknown: '착용 가능 여부 알 수 없음' } as const;
  const tone = $derived(
    best?.outlook === 'better' ? 'text-positive' : best?.outlook === 'worse' ? 'text-negative' : ''
  );
</script>

{#if best}
  <p class="title text-[20px] leading-tight {tone}">{outlookText(best.outlook, itemClass)}</p>
  <p class="mt-1.5 text-[13px] {fit.wearable === 'no' ? 'text-negative' : ''}">{wear[fit.wearable]}</p>
  {#each fit.wearNotes as n (n)}<p class="text-[13px] text-muted">{n}</p>{/each}
  {#if best.missing.length}
    <p class="mt-1.5 text-[13px]"><span class="text-muted">더 정확히 비교하려면 필요한 정보:</span> {best.missing.join(', ')}</p>
  {/if}
  {#if fit.buildLabel}<p class="mt-1.5 text-[13px] text-muted">{fit.buildLabel} 기준</p>{/if}
  {#if best.wants.length}<p class="text-[13px] text-muted">{best.slotLabel} 추천 옵션: {best.wants.join(', ')}</p>{/if}
{:else}
  <p class="title text-[20px] text-muted">비교할 수 없음</p>
  <p class="mt-1 text-[13px]">{fit.wearNotes[0]}</p>
{/if}
