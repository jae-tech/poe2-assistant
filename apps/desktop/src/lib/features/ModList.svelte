<script lang="ts">
  import type { Item } from '#lib/bindings/Item.ts';
  import { rollPosition } from '#lib/format.ts';
  import { originLabel } from '#lib/labels.ts';

  let { item }: { item: Item } = $props();
</script>

<table class="w-full">
  <thead class="sr-only"><tr><th>종류</th><th>옵션</th><th>등급</th><th>수치 위치</th></tr></thead>
  <tbody>
    {#each item.mods as m, i (i)}
      {#each m.lines as line, j (j)}
        {const roll = $derived(rollPosition(line))}
        <tr class="border-t border-line align-baseline first:border-t-0">
          <td class="w-11 py-1.5 text-[12px] text-muted">{j === 0 ? originLabel[m.origin] : ''}</td>
          <td class="py-1.5 pr-3">
            {line.text}
            <!-- Nothing on goods is measured, and a unique's own effects are in no list. -->
            {#if line.stat === null && item.goods === null && item.rarity !== 'unique'}<span class="ml-1 text-[12px] text-muted">(인식 못 함)</span>{/if}
          </td>
          <td class="w-14 py-1.5 text-right text-[12px] whitespace-nowrap text-muted">
            {j === 0 && m.tier !== null ? `${m.tier}등급` : ''}
          </td>
          <td class="w-20 py-1.5 pl-3">
            {#if roll !== null}
              <span
                class="relative block h-1 bg-line"
                role="img"
                aria-label="옵션 수치 범위의 {Math.round(roll * 100)}% 지점"
                title="옵션 수치 범위의 {Math.round(roll * 100)}% 지점"
              >
                <span class="absolute -top-[3px] h-2.5 w-[3px] -translate-x-1/2 bg-accent" style="left: {roll * 100}%"></span>
              </span>
            {/if}
          </td>
        </tr>
      {/each}
    {/each}
    {#each item.properties.flask?.effect ?? [] as e (e)}
      <tr class="border-t border-line"><td class="py-1.5 text-[12px] text-muted">효과</td><td colspan="3">{e}</td></tr>
    {/each}
    {#each item.grantedSkills as s (s)}
      <tr class="border-t border-line"><td class="py-1.5 text-[12px] text-muted">스킬</td><td colspan="3">{s}</td></tr>
    {/each}
  </tbody>
</table>
{#if item.unknownLines.length}
  <div class="mt-3 border-t border-line pt-2 text-[13px] text-muted">
    <p>인식하지 못한 내용</p>
    {#each item.unknownLines as l, i (i)}<p class="text-text">{l}</p>{/each}
  </div>
{/if}
