<script lang="ts">
  import type { Snippet } from 'svelte';
  import { page } from '$app/state';

  let { label, links = [], children }: { label: string; links?: { href: string; label: string }[]; children?: Snippet } =
    $props();
</script>

<nav class="flex w-56 shrink-0 flex-col overflow-y-auto border-r border-line bg-panel" aria-label="{label} 메뉴">
  <h2 class="title px-4 pt-4 pb-2 text-[15px]">{label}</h2>
  {#each links as l (l.href)}
    <a
      href={l.href}
      aria-current={page.url.pathname === l.href ? 'page' : undefined}
      class="px-4 py-1.5 text-muted hover:text-text aria-[current]:bg-active aria-[current]:text-text">{l.label}</a
    >
  {/each}
  {@render children?.()}
</nav>
