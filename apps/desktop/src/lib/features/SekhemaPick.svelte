<script lang="ts">
  import { untrack } from 'svelte';
  import type { SekhemaKnown } from '#lib/bindings/SekhemaKnown.ts';
  import type { SekhemaRoom } from '#lib/bindings/SekhemaRoom.ts';

  // One room of the trial map, put together by hand.
  let {
    known,
    room = { kind: null, reward: null, affliction: null, sure: true },
    action,
    onpick,
    oncancel
  }: {
    known: SekhemaKnown;
    room?: SekhemaRoom;
    action: string;
    onpick: (room: SekhemaRoom) => void;
    oncancel?: () => void;
  } = $props();

  let kind = $state(untrack(() => room.kind ?? ''));
  let reward = $state(untrack(() => room.reward ?? ''));
  let affliction = $state(untrack(() => room.affliction ?? ''));

  function pick() {
    onpick({ kind: kind || null, reward: reward || null, affliction: affliction || null, sure: true });
    kind = reward = affliction = '';
  }
</script>

<div class="mt-2 flex flex-wrap items-center gap-2 text-[13px]">
  <select class="field min-w-0 flex-1" aria-label="방" bind:value={kind}>
    <option value="">알 수 없는 방</option>
    {#each known.rooms as k (k.id)}<option value={k.id}>{k.name}</option>{/each}
  </select>
  <select class="field min-w-0 flex-1" aria-label="보상" bind:value={reward}>
    <option value="">보상 없음</option>
    {#each known.rewards as k (k.id)}<option value={k.id}>{k.name}</option>{/each}
  </select>
  <select class="field min-w-0 flex-1" aria-label="고난" bind:value={affliction}>
    <option value="">고난 없음</option>
    {#each known.afflictions as k (k.id)}<option value={k.id}>{k.name}</option>{/each}
  </select>
  <button class="btn" disabled={!kind && !reward && !affliction} onclick={pick}>{action}</button>
  {#if oncancel}<button class="btn btn-quiet" onclick={oncancel}>취소</button>{/if}
</div>
