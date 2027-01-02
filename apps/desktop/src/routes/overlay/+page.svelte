<script lang="ts">
  import { onMount } from 'svelte';
  import { LogicalSize, PhysicalPosition } from '@tauri-apps/api/dpi';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { api, live } from '#lib/api.ts';
  import type { OverlayLayout } from '#lib/bindings/OverlayLayout.ts';
  import type { OverlayState } from '#lib/bindings/OverlayState.ts';
  import type { SekhemaView } from '#lib/bindings/SekhemaView.ts';
  import type { TrialView } from '#lib/bindings/TrialView.ts';
  import ReportButton from '#lib/components/ReportButton.svelte';
  import Advice from '#lib/features/Advice.svelte';
  import CompareTable from '#lib/features/CompareTable.svelte';
  import EnhancePanel from '#lib/features/EnhancePanel.svelte';
  import ItemActions from '#lib/features/ItemActions.svelte';
  import ItemHeading from '#lib/features/ItemHeading.svelte';
  import JewelPanel from '#lib/features/JewelPanel.svelte';
  import ModList from '#lib/features/ModList.svelte';
  import SekhemaRooms from '#lib/features/SekhemaRooms.svelte';
  import TrialChoices from '#lib/features/TrialChoices.svelte';
  import UsagePanel from '#lib/features/UsagePanel.svelte';
  import { asking, price } from '#lib/format.ts';
  import { demandTone, potentialTone, shownTone, outlookText } from '#lib/labels.ts';
  import { resized } from '#lib/overlay.ts';

  let shown = $state<OverlayState | null>(null);
  let trial = $state.raw<TrialView | null>(null);
  let sekhema = $state.raw<SekhemaView | null>(null);
  let trialKey = $state('');
  let opacity = $state(94);
  let closeKey = $state('');
  let throughKey = $state('');
  let clickThrough = $state(false);
  let layout = $state.raw<OverlayLayout>({ width: 380, maxHeight: 680, pinned: false });

  onMount(() => {
    // The window is transparent; only the frame below paints.
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    // An answer that comes after a newer question is out of date.
    let newest = 0;
    const load = async () => {
      const mine = ++newest;
      const [state, view, win] = await Promise.all([api.overlayState(), api.settingsView(), api.overlayWindow()]);
      const rooms = state.view === 'sekhema' ? await api.sekhemaView() : null;
      const choices = state.view === 'trial' ? await api.trialView() : null;
      if (mine !== newest) return;
      if (choices) trial = choices;
      if (rooms) sekhema = rooms;
      shown = state;
      opacity = view.settings.overlayOpacity;
      const works = (key: string) => (view.takenHotkeys.includes(key) ? '' : key);
      closeKey = works(view.settings.hotkeys.close);
      trialKey = works(view.settings.hotkeys.trial);
      throughKey = works(view.settings.hotkeys.clickThrough);
      clickThrough = win.clickThrough;
      if (!pull) layout = win.layout;
    };
    const stops = [live(load), live(load, 'overlay-changed')];
    return () => stops.forEach((stop) => stop());
  });

  // The window is as tall as its content, so it covers no more of the game
  // than it needs. Longer content scrolls.
  const FRAME = 58; // bar, padding and border around the content
  let content = $state(0);
  const height = $derived(Math.min(layout.maxHeight, content + FRAME));
  $effect(() => {
    if (content > 0) void getCurrentWindow().setSize(new LogicalSize(layout.width, height));
  });

  // The corners are pulled here and not by the system, whose resize border
  // would also work on a pinned window. The left one is there because the
  // overlay starts at the right edge of the screen.
  type Side = 'left' | 'right';
  let pull: { side: Side; x: number; y: number; from: OverlayLayout; shown: number; at?: PhysicalPosition; scale: number } | null = null;
  async function startPull(e: PointerEvent & { currentTarget: HTMLElement }, side: Side) {
    if (e.button !== 0) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    const started = (pull = { side, x: e.screenX, y: e.screenY, from: layout, shown: height, scale: 1 });
    if (side === 'right') return;
    const [at, scale] = await Promise.all([getCurrentWindow().outerPosition(), getCurrentWindow().scaleFactor()]);
    Object.assign(started, { at, scale });
  }
  function movePull(e: PointerEvent) {
    if (!pull) return;
    const { side, x, y, from, shown, at, scale } = pull;
    if (side === 'left' && !at) return;
    const dx = side === 'left' ? x - e.screenX : e.screenX - x;
    layout = resized(from, shown, content + FRAME, dx, e.screenY - y);
    // The right edge stays where it is.
    if (at) void getCurrentWindow().setPosition(new PhysicalPosition(Math.round(at.x - (layout.width - from.width) * scale), at.y));
  }
  function endPull() {
    if (!pull) return;
    pull = null;
    void api.saveOverlayLayout(layout);
  }

  function pin() {
    layout = { ...layout, pinned: !layout.pinned };
    void api.saveOverlayLayout(layout);
  }

  const a = $derived(shown?.analysis ?? null);
  const best = $derived(a?.fit.slots[0]);
  const registered = $derived(a?.fit.slots.filter((s) => s.replaces.length) ?? []);
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && api.hideOverlay()} />

<div class="relative flex h-screen flex-col border border-bronze" style="background: color-mix(in srgb, var(--color-base) {opacity}%, transparent)">
  <div
    class="flex h-8 shrink-0 items-center border-b border-line pl-3 text-[12px] whitespace-nowrap text-muted {layout.pinned || clickThrough ? '' : 'cursor-move'}"
    data-tauri-drag-region={layout.pinned || clickThrough ? undefined : ''}
  >
    {#if clickThrough}
      <span class="text-accent" role="status">클릭 통과 중</span>
      <span class="ml-auto px-3">{throughKey ? `${throughKey}로 해제` : '트레이 메뉴에서 해제'}{closeKey && `, ${closeKey}로 닫기`}</span>
    {:else}
      <span class="pointer-events-none min-w-0 truncate">{layout.pinned ? '위치 고정됨' : '끌어서 옮기기'}</span>
      <button class="ml-auto h-full px-2 hover:bg-active hover:text-text {layout.pinned ? 'text-accent' : ''}" aria-pressed={layout.pinned} onclick={pin}>고정</button>
      <button
        class="h-full px-2 hover:bg-active hover:text-text"
        title="클릭이 게임에 전달됩니다. {throughKey ? `${throughKey} 또는 트레이 메뉴` : '트레이 메뉴'}에서 해제하세요."
        onclick={() => api.startClickThrough()}>클릭 통과</button
      >
      <ReportButton class="px-2" />
      <button class="h-full pr-3 pl-2 hover:bg-active hover:text-text" onclick={() => api.hideOverlay()}>
        닫기{closeKey && ` (${closeKey})`}
      </button>
    {/if}
  </div>
  <div class="min-h-0 flex-1 overflow-y-auto p-3">
   <div class="flex flex-col gap-3" bind:offsetHeight={content}>
    {#if shown?.view === 'trial' && trial}
      {#if shown.error}<p class="text-[13px] text-accent" role="alert">{shown.error}</p>{/if}
      <TrialChoices view={trial} {trialKey} />
    {:else if shown?.view === 'sekhema' && sekhema}
      {#if shown.error}<p class="text-[13px] text-accent" role="alert">{shown.error}</p>{/if}
      <SekhemaRooms view={sekhema} {trialKey} />
    {:else if a}
      <ItemHeading item={a.item} size="small" />
      <Advice data={a} />
      {#if shown?.view !== 'compare'}
      <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-[13px]">
        {#if a.item.class !== 'jewel' && !a.usage}
          <dt class="text-muted">아이템 점수</dt>
          <dd>{a.value.status === 'scored' ? `${a.value.grade.toUpperCase()} (${Math.round(a.value.score)}점, 시험 중)` : '점수 없음'}</dd>
        {/if}
        {#if a.resale}
          <dt class="text-muted">판매 가치</dt>
          <dd>
            <span class={demandTone[a.resale.demand]}>{a.resale.label}</span>
            <span class="text-muted">({a.resale.found.length ? a.resale.found.slice(0, 2).join(', ') : a.resale.reason})</span>
          </dd>
        {/if}
        {#if a.craft}
          <dt class="text-muted">제작 가치</dt>
          <dd>
            <span class={potentialTone[a.craft.potential]}>{a.craft.label}</span>
            {#if a.craft.addable.length}<span class="text-muted">(추가 가능: {a.craft.addable.slice(0, 2).join(', ')})</span>{/if}
          </dd>
        {/if}
        {#if a.filter}
          <dt class="text-muted">아이템 필터</dt>
          <dd>
            <span class={shownTone[a.filter.shown]}>{a.filter.label}</span>
            {#if a.filter.reason}<span class="text-muted">({a.filter.reason})</span>{/if}
          </dd>
        {/if}
        {#if !a.usage}
          <dt class="text-muted">{a.item.class === 'jewel' ? '주얼 비교' : '장비 비교'}</dt>
          <dd>{best ? outlookText(best.outlook, a.item.class) : '비교할 수 없음'}</dd>
        {/if}
        <dt class="text-muted">시세</dt>
        <dd>
          {#if a.global}
            {price(a.global)} <span class="text-muted">(글로벌{a.global.listings !== null ? `, 매물 ${a.global.listings}개` : ''})</span>{#if a.usage?.total}<span class="block">{a.usage.total}</span>{/if}
          {:else if a.listed?.estimate}
            {asking(a.listed.estimate)} <span class="text-muted">(비슷한 매물 {a.listed.similar}개, 신뢰도 {a.listed.estimate.confidence === 'low' ? '낮음' : '보통'})</span>
          {:else if a.listed?.searching}검색 중
          {:else if a.listed}판단 보류 <span class="text-muted">({a.listed.seen ? `비슷한 매물 ${a.listed.similar}개` : a.listed.note})</span>
          {:else}{a.market.status === 'unknown' ? '정보 없음' : '기록한 가격 있음'}{/if}
        </dd>
      </dl>
      {/if}
      {#key a.itemKey + shown?.view}
        {#each registered as s, i (s.slot)}
          <details open={shown?.view === 'compare' && i === 0}>
            <summary class="cursor-pointer">
              {s.slotLabel} 비교{#if i > 0}<span class="text-muted">: {outlookText(s.outlook, a.item.class)}</span>{/if}
            </summary>
            <div class="pt-2">
              {#each s.warnings as w (w)}<p class="mb-1 text-[13px] text-negative">{w}</p>{/each}
              <CompareTable slot={s} limit={5} />
            </div>
          </details>
        {/each}
        {#if shown?.view === 'compare'}
          {#each a.fit.slots.filter((s) => !s.replaces.length) as s (s.slot)}
            <p class="text-[13px] text-muted">{s.slotLabel}: {a.item.class === 'jewel' ? '등록한 주얼이 없습니다.' : '등록한 장비가 없습니다.'}</p>
          {/each}
        {/if}
        {#if a.fit.jewel?.knownBuild && a.item.identified}
          <details>
            <summary class="cursor-pointer">옵션별 도움</summary>
            <div class="pt-2 text-[13px]"><JewelPanel fit={a.fit.jewel} /></div>
          </details>
        {/if}
        {#if a.usage}
          <details>
            <summary class="cursor-pointer">아이템 설명</summary>
            <div class="pt-2 text-[13px]"><UsagePanel usage={a.usage} /></div>
          </details>
        {/if}
        {#if a.enhance}
          <details>
            <summary class="cursor-pointer">강화 안내</summary>
            <div class="pt-1"><EnhancePanel enhance={a.enhance} /></div>
          </details>
        {/if}
        {#if a.item.mods.length || !a.usage}
          <details>
            <summary class="cursor-pointer">옵션 {a.item.mods.length}개</summary>
            <div class="pt-2 text-[13px]"><ModList item={a.item} /></div>
          </details>
        {/if}
      {/key}
      <ItemActions item={a.item} slots={a.fit.slots} />
    {:else if shown?.error}
      <p role="alert">{shown.error}</p>
    {/if}
   </div>
  </div>
  {#if !layout.pinned && !clickThrough}
    {#each ['left', 'right'] as const as side (side)}
    <div
      class="absolute bottom-0 size-4 touch-none {side === 'left' ? 'left-0 cursor-nesw-resize' : 'right-0 cursor-nwse-resize'}"
      style="background: linear-gradient({side === 'left' ? 225 : 135}deg, transparent 50%, var(--color-bronze) 50%)"
      title="끌어서 크기 조절"
      data-side={side}
      role="presentation"
      onpointerdown={(e) => startPull(e, side)}
      onpointermove={movePull}
      onpointerup={endPull}
      onpointercancel={endPull}
    ></div>
    {/each}
  {/if}
</div>
