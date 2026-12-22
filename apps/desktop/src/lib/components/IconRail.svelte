<script lang="ts">
  import { page } from '$app/state';
  import Icon, { type IconName } from './Icon.svelte';

  const places: { href: string; label: string; icon: IconName }[] = [
    { href: '/', label: '홈', icon: 'home' },
    { href: '/character', label: '캐릭터', icon: 'character' },
    { href: '/items', label: '아이템', icon: 'items' },
    { href: '/settings', label: '설정', icon: 'settings' }
  ];
  const here = (href: string) =>
    href === '/' ? page.url.pathname === '/' : page.url.pathname.startsWith(href);
</script>

<nav class="flex w-16 shrink-0 flex-col border-r border-line bg-well py-2" aria-label="주 메뉴">
  {#each places as p (p.href)}
    <a
      href={p.href}
      aria-current={here(p.href) ? 'page' : undefined}
      class="flex flex-col items-center gap-0.5 border-l-2 border-transparent py-2.5 text-[11px] text-muted hover:text-text aria-[current]:border-accent aria-[current]:bg-active aria-[current]:text-accent last:mt-auto"
    >
      <Icon name={p.icon} />
      {p.label}
    </a>
  {/each}
</nav>
