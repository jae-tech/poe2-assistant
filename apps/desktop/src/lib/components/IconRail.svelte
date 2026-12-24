<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { live } from '#lib/api.ts';
  import { updates } from '#lib/updates.svelte.ts';
  import Icon, { type IconName } from './Icon.svelte';

  const places: { href: string; label: string; icon: IconName }[] = [
    { href: '/', label: '홈', icon: 'home' },
    { href: '/character', label: '캐릭터', icon: 'character' },
    { href: '/items', label: '아이템', icon: 'items' },
    { href: '/trade', label: '거래소', icon: 'trade' },
    { href: '/guide', label: '가이드', icon: 'guide' },
    { href: '/updates', label: '업데이트', icon: 'updates' },
    { href: '/settings', label: '설정', icon: 'settings' }
  ];
  onMount(() => live(updates.load, 'update-changed'));

  const here = (href: string) =>
    href === '/' ? page.url.pathname === '/' : page.url.pathname.startsWith(href);
</script>

<nav class="flex w-16 shrink-0 flex-col border-r border-line bg-well py-2" aria-label="주 메뉴">
  {#each places as p (p.href)}
    <a
      href={p.href}
      aria-current={here(p.href) ? 'page' : undefined}
      class="relative flex flex-col items-center gap-0.5 border-l-2 border-transparent py-2.5 text-[11px] text-muted hover:text-text aria-[current]:border-accent aria-[current]:bg-active aria-[current]:text-accent {p.href === '/updates' ? 'mt-auto' : ''}"
    >
      <Icon name={p.icon} />
      {p.label}
      {#if p.href === '/updates' && updates.news}
        <span class="absolute top-2 right-3.5 size-2 bg-accent"><span class="sr-only">새 버전 있음</span></span>
      {/if}
    </a>
  {/each}
</nav>
