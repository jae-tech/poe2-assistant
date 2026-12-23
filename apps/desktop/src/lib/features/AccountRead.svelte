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
          계정에서 캐릭터와 장비를 불러오는 중입니다.
        {:else if account.readAt}
          {when.format(account.readAt * 1000)}에 캐릭터 {account.characters}개를 불러왔습니다.
        {:else}
          카카오 계정으로 로그인하면 내 캐릭터와 착용 중인 장비를 불러옵니다.
        {/if}
      </p>
      {#if account.reading}
        <button class="btn btn-quiet" type="button" onclick={() => run(api.showAccount)}>창 보기</button>
        <button class="btn btn-quiet" type="button" onclick={() => run(api.cancelAccount)}>취소</button>
      {:else}
        <button class="btn" type="button" onclick={() => run(api.readAccount)}>{account.readAt ? '다시 불러오기' : '계정에서 불러오기'}</button>
      {/if}
    </div>
    {#if account.notice}<p class="text-[13px] text-accent" role="status">{account.notice}</p>{/if}
    {#if error}<p class="text-[13px] text-negative" role="alert">{error}</p>{/if}
  </section>
{/if}
