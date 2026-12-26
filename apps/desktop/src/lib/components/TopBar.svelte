<script lang="ts">
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { api, live } from '#lib/api.ts';
  import type { CharacterView } from '#lib/bindings/CharacterView.ts';
  import { version } from '#lib/changelog.ts';
  import { updates } from '#lib/updates.svelte.ts';
  import Icon from './Icon.svelte';
  import ReportButton from './ReportButton.svelte';

  let view = $state<CharacterView | null>(null);
  onMount(() => live(async () => (view = await api.characterView())));

  const win = getCurrentWindow();

  async function install() {
    await updates.install();
    // The update page says what went wrong.
    if (updates.error) await goto('/updates');
  }
</script>

<header class="flex h-12 shrink-0 items-center border-b border-line bg-well pl-4" data-tauri-drag-region>
  <span class="title pointer-events-none text-[15px] text-accent">POE2 Companion</span>
  <a class="ml-2 shrink-0 text-[12px] text-muted hover:text-text" href="/updates" aria-label="현재 버전 {version}">v{version}</a>
  <div class="ml-6 flex min-w-0 items-center gap-2 text-[13px]">
    {#if view?.active}
      {#if view.profiles.length > 1}
        <select
          class="field w-auto py-1"
          aria-label="사용 중인 캐릭터"
          value={view.active.id}
          onchange={(e) => api.setActiveProfile(Number(e.currentTarget.value))}
        >
          {#each view.profiles as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
        </select>
      {:else}
        <span class="truncate">{view.active.name}</span>
      {/if}
      <span class="truncate text-muted">
        {[view.active.stats.level && `${view.active.stats.level}레벨`, view.active.ascendancy || view.active.className]
          .filter(Boolean)
          .join(' ')}
      </span>
    {:else if view}
      <a class="text-muted underline underline-offset-4 hover:text-text" href="/character">캐릭터 등록</a>
    {/if}
  </div>
  {#if updates.view?.status === 'ready'}
    <div class="ml-auto flex shrink-0 items-center gap-3 px-3 text-[13px]" role="status">
      <a class="underline underline-offset-4 hover:text-accent" href="/updates">새 버전 {updates.view.version}</a>
      <button class="btn btn-main py-1" disabled={updates.installing} onclick={install}>
        {updates.installing ? '설치하는 중…' : '설치하고 다시 시작'}
      </button>
    </div>
  {/if}
  <div class="flex h-full shrink-0 {updates.view?.status === 'ready' ? '' : 'ml-auto'}">
    <ReportButton class="px-3 text-[12px] text-muted" />
    <button class="h-full w-11 text-muted hover:bg-active hover:text-text" aria-label="최소화" onclick={() => win.minimize()}>
      <Icon name="minimize" size={16} />
    </button>
    <button class="h-full w-11 text-muted hover:bg-active hover:text-text" aria-label="최대화" onclick={() => win.toggleMaximize()}>
      <Icon name="maximize" size={16} />
    </button>
    <button class="h-full w-11 text-muted hover:bg-negative hover:text-base" aria-label="닫기" onclick={() => win.close()}>
      <Icon name="close" size={16} />
    </button>
  </div>
</header>

<style>
  header :global(svg) { margin: auto; }
</style>
