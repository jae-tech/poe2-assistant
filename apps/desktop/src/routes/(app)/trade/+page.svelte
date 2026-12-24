<script lang="ts" module>
  import { api } from '#lib/api.ts';
  import type { Room } from '#lib/bindings/Room.ts';

  // One after another, because calls to the app can overtake each other.
  let placed = Promise.resolve();
  const send = (room: Room | null) =>
    (placed = placed.then(() => api.placeTradePage(room)).catch((e) => console.error(e)));
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { live } from '#lib/api.ts';

  // The site is a page of its own that the app lays over this box, so nothing
  // drawn inside the box can be seen while it is open.
  let box: HTMLElement;
  let ratio = $state(1);
  let host = $state<string | null>(null);
  let error = $state('');

  async function run(work: () => Promise<void>) {
    error = '';
    try {
      await work();
    } catch (e) {
      error = String(e);
    }
  }
  const open = () => run(() => api.openTradePage(null));

  function place() {
    const { x, y, width, height } = box.getBoundingClientRect();
    void send({ x, y, width, height });
  }

  onMount(() => {
    const resized = new ResizeObserver(place);
    resized.observe(box);
    // An item's search may already have opened it.
    void api.tradePageHost().then((h) => (h === null ? open() : undefined));
    const stop = live(async () => (host = await api.tradePageHost()), 'trade-page-changed');
    return () => {
      stop();
      resized.disconnect();
      void send(null);
    };
  });

  $effect(() => {
    // Another screen can have another scale at the same size.
    void ratio;
    place();
  });
</script>

<svelte:window bind:devicePixelRatio={ratio} />

<!-- The margin leaves the window's edges free for resizing it. -->
<main class="flex min-w-0 flex-1 flex-col pr-2 pb-2">
  <div class="flex shrink-0 items-center gap-1 py-1.5 pl-3">
    <h1 class="title mr-3 text-[15px]">거래소</h1>
    <button class="btn btn-quiet" onclick={() => run(() => api.stepTradePage('back'))}>뒤로</button>
    <button class="btn btn-quiet" onclick={() => run(() => api.stepTradePage('reload'))}>새로고침</button>
    <button class="btn btn-quiet" onclick={open}>처음으로</button>
    {#if error}
      <p class="ml-auto truncate text-[13px] text-negative" role="alert">{error}</p>
    {:else if host}
      <p class="ml-auto truncate text-[12px] text-muted">{host}</p>
    {/if}
  </div>
  <div class="flex min-h-0 flex-1 border border-line bg-well">
    <div class="flex flex-1 items-center justify-center" bind:this={box}>
      <p class="text-[13px] text-muted" role="status">거래소를 여는 중입니다.</p>
    </div>
  </div>
</main>
