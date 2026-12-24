<script lang="ts">
  import type { Boss } from '#lib/bindings/Boss.ts';

  let { boss, reward, open = false }: { boss: Boss; reward?: string; open?: boolean } = $props();

  const facts = $derived(
    [
      { label: '주는 피해', text: boss.deals.join(', ') },
      { label: '저항이 높음', text: boss.resists.join(', ') },
      { label: '약점', text: boss.weak.join(', ') },
      { label: '보상', text: reward ?? '' }
    ].filter((f) => f.text)
  );
</script>

<details class="border border-line bg-panel" {open}>
  <summary class="cursor-pointer px-4 py-2.5 hover:bg-active">
    <span class="font-semibold">{boss.name}</span>
    <span class="ml-2 text-[13px] text-muted">{boss.area} · 지역 레벨 {boss.level} · {boss.required ? '필수' : '선택'}</span>
    <span class="mt-0.5 block pl-4">{boss.key}</span>
  </summary>
  <div class="border-t border-line px-4 py-3">
    {#if facts.length}
      <dl class="flex flex-wrap gap-x-6 gap-y-1 text-[13px]">
        {#each facts as f (f.label)}
          <div class="flex gap-2"><dt class="text-muted">{f.label}</dt><dd>{f.text}</dd></div>
        {/each}
      </dl>
    {/if}
    {#if boss.prepare}<p class="mt-1 text-[13px]"><span class="text-muted">준비</span> {boss.prepare}</p>{/if}
    {#each boss.phases as phase, i (i)}
      {#if phase.name}<h3 class="title mt-4 text-[15px] text-accent">{phase.name}</h3>{/if}
      <table class="mt-2 w-full table-fixed text-left align-top">
        <thead class="text-[13px] text-muted">
          <tr><th class="w-[45%] py-1 pr-4 font-normal">이런 공격이 나오면</th><th class="py-1 font-normal">이렇게 피하기</th></tr>
        </thead>
        <tbody>
          {#each phase.attacks as a (a.what)}
            <tr class="border-t border-line align-top"><td class="py-1.5 pr-4">{a.what}</td><td class="py-1.5">{a.answer}</td></tr>
          {/each}
        </tbody>
      </table>
    {/each}
    {#if boss.note}<p class="mt-3 text-[13px] text-muted">{boss.note}</p>{/if}
  </div>
</details>
