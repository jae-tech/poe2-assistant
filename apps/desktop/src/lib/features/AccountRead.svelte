<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { AccountView } from '#lib/bindings/AccountView.ts';

  let account = $state<AccountView | null>(null);
  let error = $state('');
  onMount(() => live(async () => (account = await api.accountView()), 'game-changed'));

  const when = new Intl.DateTimeFormat('ko', { dateStyle: 'medium', timeStyle: 'short' });

  async function run(action: () => Promise<void>) {
    error = '';
    try {
      await action();
    } catch (e) {
      error = String(e);
    }
  }
</script>

{#if account}
  <section class="flex flex-col gap-2 border-b border-line pb-5" aria-label="내 계정">
    <div class="flex items-center gap-3">
      <p class="min-w-0 flex-1 text-[13px] text-muted">
        {#if account.reading}
          로그인한 계정에서 캐릭터와 장비를 읽고 있습니다.
        {:else if account.readAt}
          {when.format(account.readAt * 1000)}에 캐릭터 {account.characters}개를 읽었습니다.
        {:else}
          카카오 로그인으로 내 캐릭터와 입고 있는 장비를 불러옵니다.
        {/if}
      </p>
      {#if account.reading}
        <button class="btn btn-quiet" type="button" onclick={() => run(api.showAccount)}>창 보기</button>
        <button class="btn btn-quiet" type="button" onclick={() => run(api.cancelAccount)}>취소</button>
      {:else}
        <button class="btn" type="button" onclick={() => run(api.readAccount)}>{account.readAt ? '새로 읽기' : '계정에서 불러오기'}</button>
      {/if}
    </div>
    {#if account.notice}<p class="text-[13px] text-accent" role="status">{account.notice}</p>{/if}
    {#if error}<p class="text-[13px] text-negative" role="alert">{error}</p>{/if}
  </section>
{/if}
