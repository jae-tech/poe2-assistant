<script lang="ts" module>
  // Chosen by hand for this run of the app; otherwise the width decides.
  let chosen = $state<boolean | null>(null);
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import { afterNavigate } from '$app/navigation';
  import { page } from '$app/state';
  import Icon from './Icon.svelte';

  let { label, links = [], children }: { label: string; links?: { href: string; label: string }[]; children?: Snippet } =
    $props();

  const wide = new MediaQuery('min-width: 1080px', true);
  let peek = $state(false);
  const open = $derived(wide.current ? (chosen ?? true) : peek);

  function toggle() {
    if (wide.current) chosen = !open;
    else peek = !peek;
  }
  afterNavigate(() => (peek = false));
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && (peek = false)} />

<div class="relative flex shrink-0">
  {#if !open || !wide.current}
    <button
      class="flex w-9 flex-col items-center gap-2 border-r border-line bg-panel pt-3.5 text-muted hover:text-text"
      aria-expanded={open}
      aria-label="{label} 메뉴 {open ? '접기' : '펼치기'}"
      onclick={toggle}
    >
      <Icon name="menu" size={18} />
    </button>
  {/if}
  {#if open}
    <nav
      class="flex w-56 flex-col overflow-y-auto border-r border-line bg-panel {wide.current
        ? ''
        : 'absolute inset-y-0 left-9 z-10 border-r-bronze'}"
      aria-label="{label} 메뉴"
    >
      <div class="flex items-center justify-between pt-3 pr-2 pb-2 pl-4">
        <h2 class="title text-[15px]">{label}</h2>
        {#if wide.current}
          <button class="p-1 text-muted hover:text-text" aria-expanded="true" aria-label="{label} 메뉴 접기" onclick={toggle}>
            <Icon name="menu" size={18} />
          </button>
        {/if}
      </div>
      {#each links as l (l.href)}
        <a
          href={l.href}
          aria-current={page.url.pathname === l.href ? 'page' : undefined}
          class="px-4 py-1.5 text-muted hover:text-text aria-[current]:bg-active aria-[current]:text-text">{l.label}</a
        >
      {/each}
      {@render children?.()}
    </nav>
  {/if}
</div>
