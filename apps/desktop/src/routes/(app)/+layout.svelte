<script lang="ts">
  import IconRail from '#lib/components/IconRail.svelte';
  import TopBar from '#lib/components/TopBar.svelte';

  let { children } = $props();
</script>

<div class="flex h-screen flex-col">
  <TopBar />
  <div class="flex min-h-0 flex-1">
    <IconRail />
    {@render children()}
  </div>
</div>
