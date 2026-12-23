<script lang="ts">
  import type { SlotComparison } from '#lib/bindings/SlotComparison.ts';
  import { num, signed, statValue } from '#lib/format.ts';

  let { slot, limit = Infinity }: { slot: SlotComparison; limit?: number } = $props();
  let all = $state(false);
  const shown = $derived(all ? slot.deltas : slot.deltas.slice(0, limit));
  const rest = $derived(slot.deltas.slice(shown.length));
  const worse = $derived(rest.filter((d) => d.after < d.before).length);

  const whole = (n: number) => num(Math.round(n));
  const tone = (n: number) => (n > 0 ? 'text-positive' : 'text-negative');
</script>

<table class="w-full">
  <thead class="text-left text-[12px] text-muted">
    <tr>
      <th class="pb-1 font-normal">항목</th>
      <th class="pb-1 text-right font-normal">지금</th>
      <th class="pb-1 text-right font-normal">교체 후</th>
      <th class="w-16 pb-1 text-right font-normal">차이</th>
    </tr>
  </thead>
  <tbody>
    {#each slot.skillDamage as d (d.skill + d.boss)}
      {const percent = $derived(d.before > 0 ? (d.after / d.before - 1) * 100 : null)}
      <tr class="border-t border-line font-semibold">
        <td class="py-1.5">{d.skill} 피해<span class="ml-1 text-[12px] font-normal text-muted">{d.boss ? '최상위 보스' : '일반 몬스터'}</span></td>
        <td class="text-right">{whole(d.before)}</td>
        <td class="text-right">{whole(d.after)}</td>
        <td class="text-right {percent === null || signed(percent) === '0' ? '' : tone(percent)}">{percent === null ? '신규' : signed(percent) + '%'}</td>
      </tr>
    {/each}
    {#if slot.weaponDps}
      {const d = $derived(slot.weaponDps)}
      <tr class="border-t border-line font-semibold">
        <td class="py-1.5">무기 DPS</td>
        <td class="text-right">{num(d.before)}</td>
        <td class="text-right">{num(d.after)}</td>
        <td class="text-right {tone(d.after - d.before)}">{signed(d.after - d.before)}</td>
      </tr>
    {/if}
    {#each shown as d (d.stat)}
      <tr class="border-t border-line">
        <td class="py-1.5">{d.label}</td>
        <td class="text-right text-muted">{statValue(d, d.before)}</td>
        <td class="text-right">{statValue(d, d.after)}</td>
        <td class="text-right {tone(d.after - d.before)}">{signed(d.after - d.before)}</td>
      </tr>
    {:else}
      {#if !slot.weaponDps && !slot.skillDamage.length}<tr><td colspan="4" class="py-1.5 text-muted">달라지는 수치가 없습니다.</td></tr>{/if}
    {/each}
  </tbody>
</table>
{#if slot.skillDamage.length}
  <p class="mt-1 text-[12px] text-muted">스킬 피해는 PoB2로 계산한 초당 피해(DPS)이며, 두 장비를 비교하는 용도로만 참고하세요.</p>
{/if}
{#if rest.length}
  <button class="mt-1 text-[13px] text-accent underline underline-offset-4" onclick={() => (all = true)}>
    나머지 {rest.length}개 보기{worse ? ` (감소 ${worse}개)` : ''}
  </button>
{/if}
