<script lang="ts">
  import type { Craft } from '#lib/bindings/Craft.ts';
  import { potentialTone } from '#lib/labels.ts';

  let { craft }: { craft: Craft } = $props();
</script>

<p class="title text-[20px] leading-tight {potentialTone[craft.potential]}">{craft.label}</p>
<p class="mt-1 text-[13px]">{craft.reason}.</p>
{#if craft.addable.length}
  <p class="mt-1 text-[13px]"><span class="text-muted">더 붙일 수 있는 옵션:</span> {craft.addable.join(', ')}</p>
  <p class="mt-1 text-[12px] text-muted">원하는 옵션이 붙을 확률과 제작 비용은 계산하지 않습니다.</p>
{/if}
