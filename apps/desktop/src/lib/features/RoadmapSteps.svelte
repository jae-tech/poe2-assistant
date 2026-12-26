<script lang="ts">
  import { api } from '#lib/api.ts';
  import type { Confirmed } from '#lib/bindings/Confirmed.ts';
  import type { Profile } from '#lib/bindings/Profile.ts';
  import type { Roadmap } from '#lib/bindings/Roadmap.ts';
  import type { StepKind } from '#lib/bindings/StepKind.ts';
  import { unknownResistances } from '#lib/profile.ts';

  let { roadmap, me }: { roadmap: Roadmap; me: Profile } = $props();

  let before = $state<{ profile: number; confirmed: Confirmed } | null>(null);
  let error = $state('');

  const links: Record<StepKind, [string, string]> = $derived({
    gear: ['/character/gear', '착용 장비'],
    resistance: ['/character', '능력치'],
    gems: ['/character/build', '빌드 파일'],
    passives: roadmap.passivesKnown ? ['/character/passives', '찍은 패시브'] : ['/character/build', '빌드 파일'],
    rewards: ['/guide', '퀘스트 보상'],
    trial: ['/guide', '전직 시련'],
    endgame: ['/guide/endgame', '엔드게임']
  });
  const unknown = $derived(unknownResistances(me));

  async function confirm(confirmed: Confirmed, undo: typeof before) {
    error = '';
    try {
      await api.confirmRoadmap(confirmed);
      before = undo;
    } catch (e) {
      error = String(e);
    }
  }
</script>

<section class="plate">
  <h2 class="title text-[17px]">지금 할 일</h2>
  <p class="mb-2 text-[13px] text-muted">{roadmap.level}레벨에서 급한 것부터 표시합니다.</p>
  {#if roadmap.steps.length}
    <ol>
      {#each roadmap.steps as step, i (step.text)}
        {const kind = $derived(step.kind)}
        <li class="flex items-start gap-3 border-t border-line py-2.5">
          <span class="title w-4 shrink-0 text-accent">{i + 1}</span>
          <div class="min-w-0 flex-1">
            <h3 class="font-semibold">{step.text}</h3>
            {#each step.details as line, j (j)}<p class="text-[13px] text-muted">{line}</p>{/each}
            <a class="text-[13px] text-accent underline underline-offset-4" href={links[kind][0]}>{links[kind][1]} 보기</a>
          </div>
          {#if kind === 'gems' || (kind === 'passives' && !roadmap.passivesKnown)}
            <button
              class="btn shrink-0"
              aria-label="{step.text} 완료"
              onclick={() =>
                confirm({ ...roadmap.confirmed, [kind]: roadmap.level }, { profile: me.id, confirmed: roadmap.confirmed })}
            >
              완료
            </button>
          {/if}
        </li>
      {/each}
    </ol>
  {:else}
    <p>지금 레벨에서 급하게 바꿀 것이 없습니다.</p>
  {/if}
  {#if before?.profile === me.id}
    <p class="mt-1 flex items-center gap-3 text-[13px]" role="status">
      완료로 표시했습니다. 빌드 파일에서 다음 변경이 있는 레벨이 되면 다시 알려 드립니다.
      <button class="btn" onclick={() => confirm(before!.confirmed, null)}>되돌리기</button>
    </p>
  {/if}
  {#if error}<p class="mt-1 text-[13px] text-negative" role="alert">{error}</p>{/if}
  {#if unknown}
    <p class="mt-2 text-[13px] text-muted">
      저항은 아직 비교하지 않았습니다. <a class="text-accent underline underline-offset-4" href="/character">{unknown}</a>
    </p>
  {/if}
</section>
