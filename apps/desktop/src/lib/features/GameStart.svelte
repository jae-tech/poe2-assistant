<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { CharacterView } from '#lib/bindings/CharacterView.ts';
  import type { GameView } from '#lib/bindings/GameView.ts';
  import AccountRead from './AccountRead.svelte';
  import { missingCharacter, startSteps } from '#lib/start.ts';

  let { character, about }: { character: CharacterView; about: string } = $props();

  let game = $state<GameView | null>(null);
  let error = $state('');
  onMount(() => live(async () => (game = await api.gameView()), 'game-changed'));

  const me = $derived(character.active);
  const hidden = $derived(character.inGameHidden ? character.inGame : null);

  async function run(action: () => Promise<void>) {
    error = '';
    try {
      await action();
    } catch (e) {
      error = String(e);
    }
  }
</script>

{#if game}
  <section class="flex flex-col gap-3 border-b border-line pb-6">
    <div class="flex items-center gap-6">
      <div class="min-w-0 flex-1">
        {#if me}
          <h1 class="title text-[28px] leading-tight">{me.name}</h1>
          <p class="text-muted">{about || '레벨과 직업을 아직 입력하지 않았습니다.'}</p>
        {:else}
          <h1 class="title text-[22px]">아직 캐릭터가 없습니다</h1>
          <p class="text-muted">{missingCharacter(game.log, hidden)}</p>
          <p class="mt-1 flex gap-4 text-[13px]">
            {#if hidden}
              <button class="text-accent underline underline-offset-4" onclick={() => run(api.showInGameCharacter)}>{hidden} 다시 보기</button>
            {:else if game.log === 'missing' || game.log === 'off'}
              <a class="text-accent underline underline-offset-4" href="/settings/game">설정 열기</a>
            {/if}
            <a class="text-accent underline underline-offset-4" href="/character">직접 등록</a>
          </p>
        {/if}
      </div>
      {#if game.running}
        <p class="text-positive">게임 실행 중</p>
      {:else}
        <button class="btn btn-main px-8 py-2.5 text-[16px]" disabled={game.step !== null} onclick={() => run(api.startGame)}>
          {game.step ? '시작하는 중' : '게임 시작'}
        </button>
      {/if}
    </div>

    {#if !me}<AccountRead />{/if}
    {#if game.step}
      <div class="flex items-end gap-6">
        <ol class="grid flex-1 grid-cols-3 gap-1 text-[13px]" aria-label="게임 시작 진행">
          {#each startSteps(game.step) as s (s.label)}
            <li
              class="border-t-2 pt-1.5 {s.state === 'done'
                ? 'border-positive'
                : s.state === 'now'
                  ? 'border-accent text-accent'
                  : 'border-line text-muted'}"
              aria-current={s.state === 'now' ? 'step' : undefined}
            >
              {s.label}{#if s.state === 'done'}<span class="text-muted"> 완료</span>{/if}
            </li>
          {/each}
        </ol>
        <button class="btn btn-quiet" onclick={() => run(api.showStart)}>진행 창 보기</button>
        {#if game.step !== 'starting'}<button class="btn btn-quiet" onclick={() => run(api.cancelStart)}>취소</button>{/if}
      </div>
    {/if}
    {#if game.notice}<p class="text-accent" role="status">{game.notice}</p>{/if}
    {#if error}<p class="text-negative" role="alert">{error}</p>{/if}
  </section>
{/if}
