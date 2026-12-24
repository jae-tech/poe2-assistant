<script lang="ts">
  import type { Resale } from '#lib/bindings/Resale.ts';
  import { demandTone } from '#lib/labels.ts';

  let { resale }: { resale: Resale } = $props();
</script>

<p class="title text-[20px] leading-tight {demandTone[resale.demand]}">{resale.label}</p>
<p class="mt-1 text-[13px]">{resale.reason}.</p>
{#if resale.found.length}
  <p class="mt-1 text-[13px]"><span class="text-muted">많이 찾는 옵션:</span> {resale.found.join(', ')}</p>
{/if}
<p class="mt-1 text-[12px] text-muted">내 빌드와 관계없이 옵션과 아이템 필터로 판단한 결과입니다. 실제 가격은 거래소에서 확인하세요.</p>
