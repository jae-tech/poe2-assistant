<script lang="ts">
  import type { ItemValueResult } from '#lib/bindings/ItemValueResult.ts';

  let { value }: { value: ItemValueResult } = $props();

  const parts = { quality: '옵션 수치', effective: '유용한 옵션', synergy: '옵션 시너지', base: '무기 DPS·방어 수치' } as const;
</script>

{#if value.status === 'withheld'}
  <p class="title text-[20px] text-muted">점수 없음</p>
  <p class="mt-1 text-[13px]">{value.reason}</p>
{:else}
  <p class="flex items-baseline gap-2">
    <span class="title text-[26px] leading-tight">{value.grade.toUpperCase()}</span>
    <span>{Math.round(value.score)}점</span>
    <span class="text-[13px] text-muted">신뢰도 {value.confidence === 'low' ? '낮음' : '보통'}</span>
  </p>
  <dl class="mt-2 grid grid-cols-[auto_1fr] items-center gap-x-3 gap-y-1 text-[13px]">
    {#each Object.entries(parts).filter(([key]) => value.components[key as keyof typeof parts] !== null) as [key, label] (key)}
      {const share = $derived(value.components[key as keyof typeof parts] ?? 0)}
      <dt class="text-muted">{label}</dt>
      <dd class="h-1.5 bg-line" role="img" aria-label="{Math.round(share * 100)}%">
        <span class="block h-full bg-bronze" style="width: {share * 100}%"></span>
      </dd>
    {/each}
  </dl>
  {#if value.builds.length}
    <p class="mt-2 text-[13px]"><span class="text-muted">어울리는 빌드:</span> {value.builds.slice(0, 2).map((b) => b.label).join(', ')}</p>
  {/if}
  <p class="mt-2 text-[12px] text-muted">시험 중인 점수이며 실제 시세와는 관계없습니다.</p>
{/if}
