<script lang="ts" module>
  import { api } from '#lib/api.ts';
  import { remembering } from '#lib/pictures.ts';

  const picture = remembering((raw) => api.itemPicture(raw));
</script>

<script lang="ts">
  import type { Snippet } from 'svelte';

  // The space is there from the start, so nothing moves when the picture
  // arrives. The item's name stands next to it, so it needs no words.
  // Where it stands alone, `children` says what it is until there is one.
  let { raw, class: size, children }: { raw: string; class: string; children?: Snippet } = $props();
  // Data that is loaded again brings the same text.
  const item = $derived(raw);
  let src = $state<string | null>(null);

  $effect(() => {
    let current = true;
    src = null;
    void picture(item).then((found) => {
      if (current) src = found;
    });
    return () => (current = false);
  });
</script>

<div class="flex shrink-0 items-center justify-center {size}">
  {#if src}<img class="max-h-full max-w-full object-contain" {src} alt="" />{:else}{@render children?.()}{/if}
</div>
