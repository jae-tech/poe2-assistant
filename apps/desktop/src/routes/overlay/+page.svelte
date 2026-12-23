<script lang="ts">
  import { onMount } from 'svelte';
  import { LogicalSize } from '@tauri-apps/api/dpi';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { api, live } from '#lib/api.ts';
  import type { OverlayState } from '#lib/bindings/OverlayState.ts';
  import Advice from '#lib/features/Advice.svelte';
  import CompareTable from '#lib/features/CompareTable.svelte';
  import EnhancePanel from '#lib/features/EnhancePanel.svelte';
  import ItemActions from '#lib/features/ItemActions.svelte';
  import ItemHeading from '#lib/features/ItemHeading.svelte';
  import ModList from '#lib/features/ModList.svelte';
  import { price } from '#lib/format.ts';
  import { outlookLabel } from '#lib/labels.ts';

  let shown = $state<OverlayState | null>(null);
  let opacity = $state(94);
  let closeKey = $state('');

  onMount(() => {
    // The window is transparent; only the frame below paints.
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    const load = async () => {
      const [state, view] = await Promise.all([api.overlayState(), api.settingsView()]);
      shown = state;
      opacity = view.settings.overlayOpacity;
      const { close } = view.settings.hotkeys;
      closeKey = view.takenHotkeys.includes(close) ? '' : close;
    };
    const stops = [live(load), live(load, 'overlay-changed')];
    return () => stops.forEach((stop) => stop());
  });

  // The window is as tall as its content, so it covers no more of the game
  // than it needs. Longer content scrolls.
  const WIDTH = 380;
  const MAX_HEIGHT = 680;
  const FRAME = 58; // bar, padding and border around the content
  let content = $state(0);
  $effect(() => {
    if (content > 0) void getCurrentWindow().setSize(new LogicalSize(WIDTH, Math.min(MAX_HEIGHT, content + FRAME)));
  });

  const a = $derived(shown?.analysis ?? null);
  const best = $derived(a?.fit.slots[0]);
  const registered = $derived(a?.fit.slots.filter((s) => s.replaces.length) ?? []);
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && api.hideOverlay()} />

<div class="flex h-screen flex-col border border-bronze" style="background: color-mix(in srgb, var(--color-base) {opacity}%, transparent)">
  <div class="flex h-8 shrink-0 cursor-move items-center border-b border-line pl-3 text-[12px] text-muted" data-tauri-drag-region>
    <span class="pointer-events-none">끌어서 옮기기</span>
    <button class="ml-auto h-full px-3 hover:bg-active hover:text-text" onclick={() => api.hideOverlay()}>
      닫기{closeKey && ` (${closeKey})`}
    </button>
  </div>
  <div class="min-h-0 flex-1 overflow-y-auto p-3">
   <div class="flex flex-col gap-3" bind:offsetHeight={content}>
    {#if a}
      <ItemHeading item={a.item} size="small" />
      <Advice data={a} />
      {#if shown?.view !== 'compare'}
      <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-[13px]">
        <dt class="text-muted">아이템 점수</dt>
        <dd>{a.value.status === 'scored' ? `${a.value.grade.toUpperCase()} (${Math.round(a.value.score)}점, 시험 중)` : '점수 없음'}</dd>
        <dt class="text-muted">장비 비교</dt>
        <dd>{best ? outlookLabel[best.outlook] : '비교할 수 없음'}</dd>
        <dt class="text-muted">시세</dt>
        <dd>
          {#if a.global}
            {price(a.global)} <span class="text-muted">(글로벌{a.global.listings !== null ? `, 매물 ${a.global.listings}개` : ''})</span>
          {:else}{a.market.status === 'unknown' ? '정보 없음' : '기록한 가격 있음'}{/if}
        </dd>
      </dl>
      {/if}
      {#key a.itemKey + shown?.view}
        {#each registered as s, i (s.slot)}
          <details open={shown?.view === 'compare' && i === 0}>
            <summary class="cursor-pointer">
              {s.slotLabel} 비교{#if i > 0}<span class="text-muted">: {outlookLabel[s.outlook]}</span>{/if}
            </summary>
            <div class="pt-2">
              {#each s.warnings as w (w)}<p class="mb-1 text-[13px] text-negative">{w}</p>{/each}
              <CompareTable slot={s} limit={5} />
            </div>
          </details>
        {/each}
        {#if shown?.view === 'compare'}
          {#each a.fit.slots.filter((s) => !s.replaces.length) as s (s.slot)}
            <p class="text-[13px] text-muted">{s.slotLabel}: 등록한 장비가 없습니다.</p>
          {/each}
        {/if}
        {#if a.enhance}
          <details>
            <summary class="cursor-pointer">강화 안내</summary>
            <div class="pt-1"><EnhancePanel enhance={a.enhance} /></div>
          </details>
        {/if}
        <details>
          <summary class="cursor-pointer">옵션 {a.item.mods.length}개</summary>
          <div class="pt-2 text-[13px]"><ModList item={a.item} /></div>
        </details>
      {/key}
      <ItemActions item={a.item} />
    {:else if shown?.error}
      <p role="alert">{shown.error}</p>
    {/if}
   </div>
  </div>
</div>
