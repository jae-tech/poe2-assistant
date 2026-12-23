<script lang="ts">
  import type { BuildGem } from '#lib/bindings/BuildGem.ts';
  import type { BuildSkill } from '#lib/bindings/BuildSkill.ts';
  import { gemsAt } from '#lib/gems.ts';

  let { skills, level }: { skills: BuildSkill[]; level: number | null } = $props();

  const shown = $derived(gemsAt(skills, level));
</script>

{#snippet gem(g: BuildGem)}
  <li class="border border-line bg-well px-2 py-1 text-[13px]">
    {g.name}
    {#if level !== null && g.maxLevel < 100}<span class="ml-1 text-muted">{g.maxLevel}레벨까지</span>{/if}
    {#if g.note}<span class="block text-muted">{g.note}</span>{/if}
  </li>
{/snippet}

<h2 class="title text-[17px]">{level === null ? '스킬과 보조 젬' : `${level}레벨에 쓸 스킬과 보조 젬`}</h2>
<p class="mb-2 text-[13px] text-muted">
  빌드 파일에 적힌 젬입니다. 게임에서 실제로 장착한 젬과 다를 수 있습니다.
</p>
{#if shown.now.length}
  <div class="border border-line bg-panel">
    {#each shown.now as s, i (i)}
      <section class="border-t border-line px-4 py-3 first:border-0">
        <div class="mb-1.5 flex items-baseline gap-3">
          <h3 class="title text-[15px]">{s.gem.name}</h3>
          {#if level === null || s.gem.maxLevel < 100}
            <span class="text-[13px] text-muted">{s.gem.minLevel}~{s.gem.maxLevel}레벨</span>
          {/if}
        </div>
        {#if s.supports.length}
          <ul class="flex flex-wrap items-start gap-1.5" aria-label="{s.gem.name} 보조 젬">
            {#each s.supports as g, j (j)}{@render gem(g)}{/each}
          </ul>
        {:else}
          <p class="text-[13px] text-muted">지금 레벨에 적힌 보조 젬이 없습니다.</p>
        {/if}
        {#if s.gem.note}<p class="mt-2 text-[13px] whitespace-pre-line text-muted">{s.gem.note}</p>{/if}
      </section>
    {/each}
  </div>
{:else}
  <p>지금 레벨에 쓸 스킬이 빌드 파일에 없습니다.</p>
{/if}
{#if shown.next.length}
  <details class="mt-4">
    <summary class="cursor-pointer">앞으로 바꿀 젬</summary>
    <ul class="mt-2 border border-line bg-panel px-4 py-2">
      {#each shown.next as step (step.level)}
        <li class="flex gap-4 py-1.5">
          <span class="w-16 shrink-0 text-muted">{step.level}레벨</span>
          <ul>
            {#each step.changes as change, i (i)}
              <li>
                {change.skill}{#if change.add.length}: <strong>{change.add.join(', ')}</strong> 추가{/if}{#if change.drop.length}{change.add.length ? ', ' : ': '}{change.drop.join(', ')} 빼기{/if}
              </li>
            {/each}
          </ul>
        </li>
      {/each}
    </ul>
  </details>
{/if}
