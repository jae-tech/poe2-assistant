<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '#lib/api.ts';
  import { when } from '#lib/format.ts';
  import { changelog, version } from '#lib/changelog.ts';
  import { updates } from '#lib/updates.svelte.ts';

  onMount(() => updates.markSeen());

  const view = $derived(updates.view);
  const busy = $derived(view?.status === 'checking' || view?.status === 'downloading');
  const status = $derived.by(() => {
    switch (view?.status) {
      case 'checking': return '새 버전을 확인하는 중입니다.';
      case 'downloading': return `${view.version} 버전을 다운로드하는 중입니다.`;
      case 'latest': return '최신 버전입니다.';
      case 'failed': return '업데이트하지 못했습니다.';
      case 'unknown': return view.automatic ? '' : '아직 확인하지 않았습니다.';
      default: return '';
    }
  });

  async function setAutomatic(e: Event & { currentTarget: HTMLInputElement }) {
    const box = e.currentTarget;
    updates.error = '';
    try {
      await api.setAutoUpdate(box.checked);
    } catch (err) {
      box.checked = !box.checked;
      updates.error = String(err);
    }
  }
</script>

{#snippet list(changes: string[])}
  <ul class="list-disc space-y-1 pl-5">
    {#each changes as c (c)}<li>{c}</li>{/each}
  </ul>
{/snippet}

<main class="min-w-0 flex-1 overflow-y-auto">
  <div class="mx-auto flex max-w-[680px] flex-col gap-6 p-6">
    <section>
      <h1 class="title text-[22px]">업데이트</h1>
      <div class="mt-1 flex flex-wrap items-center gap-3">
        <p>현재 버전 {version}</p>
        {#if status}<p class="text-[13px] text-muted" role="status">{status}</p>{/if}
        {#if view?.status !== 'ready'}
          <button class="btn ml-auto" disabled={busy} onclick={() => api.checkUpdate()}>업데이트 확인</button>
        {/if}
      </div>
      {#if view?.checkedAt}<p class="text-[13px] text-muted">마지막 확인 {when(view.checkedAt)}</p>{/if}
      {#if view?.error}
        <p class="mt-2 text-[13px] text-negative [overflow-wrap:anywhere]">인터넷 연결을 확인하고 다시 시도해 주세요. 오류 내용: {view.error}</p>
      {/if}
      {#if view?.notInstalled}
        <p class="mt-2 text-negative" role="alert">
          {view.notInstalled} 버전을 설치하지 못해 이전 버전으로 다시 시작했습니다. 새 버전이 준비되면 다시 설치해 주세요.
        </p>
      {/if}
      {#if view}
        <label class="mt-4 flex items-start gap-3">
          <input class="mt-1 accent-accent" type="checkbox" checked={view.automatic} onchange={setAutomatic} />
          <span>
            자동 업데이트
            <span class="block text-[13px] text-muted">
              새 버전을 자동으로 다운로드하고, 앱을 사용하지 않을 때나 종료할 때 설치합니다. 끄면 '업데이트 확인'을 눌러 직접 다운로드하고 설치해야 합니다.
            </span>
          </span>
        </label>
      {/if}
      {#if updates.error}<p class="mt-2 text-negative" role="alert">{updates.error}</p>{/if}
    </section>

    {#if view?.status === 'ready'}
      <section class="plate">
        <h2 class="title mb-1 text-[17px]">{view.version} 버전을 설치할 수 있습니다</h2>
        {@render list(view.changes)}
        <div class="mt-3 flex flex-wrap items-center gap-3">
          <button class="btn btn-main" disabled={updates.installing} onclick={updates.install}>
            {updates.installing ? '설치하는 중…' : '지금 설치하고 다시 시작'}
          </button>
          {#if view.automatic}
            <p class="text-[13px] text-muted">지금 설치하지 않아도 앱을 사용하지 않을 때나 종료할 때 자동으로 설치됩니다.</p>
          {/if}
        </div>
      </section>
    {/if}

    {#each changelog as c, i (c.version)}
      <section class="border-t border-line pt-4">
        <h2 class="mb-2 flex items-baseline gap-3">
          <span class="title text-[17px] {i === 0 ? 'text-accent' : ''}">{c.version}</span>
          <span class="text-[13px] text-muted">{c.date.replaceAll('-', '. ')}{i === 0 ? ', 현재 버전' : ''}</span>
        </h2>
        {@render list(c.changes)}
      </section>
    {/each}
  </div>
</main>
