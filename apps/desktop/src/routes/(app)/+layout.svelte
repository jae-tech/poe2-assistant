<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { goto } from '$app/navigation';
  import IconRail from '#lib/components/IconRail.svelte';
  import TopBar from '#lib/components/TopBar.svelte';

  let { children } = $props();

  // A key pressed in the game can ask for a screen.
  onMount(() => {
    const stop = listen<string>('open-page', ({ payload }) => void goto(payload));
    return () => void stop.then((f) => f());
  });
</script>

<div class="flex h-screen flex-col">
  <TopBar />
  <div class="flex min-h-0 flex-1">
    <IconRail />
    {@render children()}
  </div>
</div>
