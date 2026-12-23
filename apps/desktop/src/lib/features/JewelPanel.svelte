<script lang="ts">
  import type { JewelFit } from '#lib/bindings/JewelFit.ts';
  import { num } from '#lib/format.ts';
  import { jewelUseLabel, jewelUseTone } from '#lib/labels.ts';

  let { fit }: { fit: JewelFit } = $props();
</script>

{#if fit.knownBuild}
  <ul class="space-y-1.5">
    {#each fit.lines as l, i (i)}
      <li>
        <span class="block">{l.text}</span>
        <span class="text-[12px] {jewelUseTone[l.verdict]}">
          {jewelUseLabel[l.verdict]}{#if l.damage !== null && l.damage >= 0.0005}, 스킬 피해 +{num(l.damage * 100)}%{/if}
        </span>
        {#if l.when}<span class="text-[12px] text-muted">({l.when})</span>{/if}
        {#if l.perPassive}<span class="text-[12px] text-muted">(반경 안의 패시브마다 적용)</span>{/if}
      </li>
    {/each}
  </ul>
  <p class="mt-2 text-[12px] text-muted">스킬 피해는 이 옵션 하나만 더했을 때의 증가량입니다.</p>
{:else}
  <p class="text-[13px]">빌드 파일이나 빌드 유형을 등록하면 옵션마다 내 빌드에 도움이 되는지 표시합니다.</p>
{/if}
