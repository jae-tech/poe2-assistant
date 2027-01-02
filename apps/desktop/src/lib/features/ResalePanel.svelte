<script lang="ts">
  import type { Resale } from '#lib/bindings/Resale.ts';
  import { demandTone } from '#lib/labels.ts';

  let { resale }: { resale: Resale } = $props();
</script>

<p class="title text-[20px] leading-tight {demandTone[resale.demand]}">{resale.label}</p>
<p class="mt-1 text-[13px]">{resale.reason}.</p>
{#if resale.found.length}
  <h3 class="mt-2 text-[12px] text-muted">판매에 도움 되는 점</h3>
  <ul class="text-[13px]">
    {#each resale.found as line (line)}<li class="flex gap-1.5"><span class="text-positive" aria-hidden="true">✓</span>{line}</li>{/each}
  </ul>
{/if}
{#if resale.lacking.length}
  <h3 class="mt-2 text-[12px] text-muted">아쉬운 점</h3>
  <ul class="text-[13px]">
    {#each resale.lacking as line (line)}<li class="flex gap-1.5"><span class="text-accent" aria-hidden="true">△</span>{line}</li>{/each}
  </ul>
{/if}
<p class="mt-2 text-[12px] text-muted">내 빌드와 관계없이 옵션과 아이템 필터로 판단한 결과입니다. 실제 가격은 거래소에서 확인하세요.</p>
