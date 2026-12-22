<script lang="ts">
  import type { SlotComparison } from '#lib/bindings/SlotComparison.ts';
  import { num, signed, statValue } from '#lib/format.ts';

  let { slot }: { slot: SlotComparison } = $props();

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
    {#if slot.weaponDps}
      {const d = $derived(slot.weaponDps)}
      <tr class="border-t border-line font-semibold">
        <td class="py-1.5">무기 DPS</td>
        <td class="text-right">{num(d.before)}</td>
        <td class="text-right">{num(d.after)}</td>
        <td class="text-right {tone(d.after - d.before)}">{signed(d.after - d.before)}</td>
      </tr>
    {/if}
    {#each slot.deltas as d (d.stat)}
      <tr class="border-t border-line">
        <td class="py-1.5">{d.label}</td>
        <td class="text-right text-muted">{statValue(d, d.before)}</td>
        <td class="text-right">{statValue(d, d.after)}</td>
        <td class="text-right {tone(d.after - d.before)}">{signed(d.after - d.before)}</td>
      </tr>
    {:else}
      {#if !slot.weaponDps}<tr><td colspan="4" class="py-1.5 text-muted">달라지는 수치가 없습니다.</td></tr>{/if}
    {/each}
  </tbody>
</table>
