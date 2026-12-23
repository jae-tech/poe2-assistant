<script lang="ts">
  import type { Usage } from '#lib/bindings/Usage.ts';

  let { usage }: { usage: Usage } = $props();
</script>

{#each usage.effects as e, i (i)}
  <p class="border-t border-line py-1.5 first:border-0 first:pt-0">{e}</p>
{:else}
  <p class="text-muted">아이템 정보에 설명이 없습니다.</p>
{/each}
