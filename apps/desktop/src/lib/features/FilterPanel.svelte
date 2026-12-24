<script lang="ts">
  import type { FilterVerdict } from '#lib/bindings/FilterVerdict.ts';
  import { shownTone } from '#lib/labels.ts';

  let { filter }: { filter: FilterVerdict } = $props();
</script>

<p>
  <span class={shownTone[filter.shown]}>{filter.label}</span>
  {#if filter.reason}<span class="text-[13px] text-muted">({filter.reason})</span>{/if}
</p>
<p class="mt-1 text-[12px] text-muted">
  {filter.filter} 기준.
  {#if filter.shown === 'hidden'}필터는 바닥에 떨어진 아이템용이라, 숨김이어도 판매 가치를 낮추지 않습니다.{/if}
  <a class="text-accent underline underline-offset-4" href="/settings/data">필터 변경</a>
</p>
