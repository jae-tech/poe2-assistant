<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { OverlayState } from '#lib/bindings/OverlayState.ts';
  import Advice from '#lib/features/Advice.svelte';
  import CompareTable from '#lib/features/CompareTable.svelte';
  import ItemActions from '#lib/features/ItemActions.svelte';
  import ItemHeading from '#lib/features/ItemHeading.svelte';
  import ModList from '#lib/features/ModList.svelte';
  import { outlookLabel } from '#lib/labels.ts';

  let shown = $state<OverlayState | null>(null);
  let opacity = $state(94);

  onMount(() => {
    // The window is transparent; only the frame below paints.
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    const load = async () => {
      const [state, view] = await Promise.all([api.overlayState(), api.settingsView()]);
      shown = state;
      opacity = view.settings.overlayOpacity;
    };
    const stops = [live(load), live(load, 'overlay-changed')];
    return () => stops.forEach((stop) => stop());
  });

  const a = $derived(shown?.analysis ?? null);
  const best = $derived(a?.fit.slots[0]);
</script>

<svelte:window onkeydown={(e) => e.key === 'Escape' && api.hideOverlay()} />

<div class="flex h-screen flex-col border border-bronze" style="background: color-mix(in srgb, var(--color-base) {opacity}%, transparent)">
  <div class="flex h-8 shrink-0 cursor-move items-center border-b border-line pl-3 text-[12px] text-muted" data-tauri-drag-region>
    <span class="pointer-events-none">끌어서 옮기기</span>
    <button class="ml-auto h-full px-3 hover:bg-active hover:text-text" onclick={() => api.hideOverlay()}>닫기</button>
  </div>
  <div class="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-3">
    {#if a}
      <ItemHeading item={a.item} size="small" />
      <Advice data={a} />
      <dl class="grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-[13px]">
        <dt class="text-muted">자체 가치</dt>
        <dd>{a.value.status === 'scored' ? `${a.value.grade.toUpperCase()} (${Math.round(a.value.score)}점, 검증 중)` : '점수 없음'}</dd>
        <dt class="text-muted">내 장비</dt>
        <dd>{best ? outlookLabel[best.outlook] : '비교 안 함'}</dd>
        <dt class="text-muted">시세</dt>
        <dd>{a.market.status === 'unknown' ? '미확인' : `직접 기록한 가격 있음`}</dd>
      </dl>
      {#key a.itemKey + shown?.view}
        {#if best?.replaces.length}
          <details open={shown?.view === 'compare'}>
            <summary class="cursor-pointer">{best.slotLabel} 비교</summary>
            <div class="pt-2">
              {#each best.warnings as w (w)}<p class="mb-1 text-[13px] text-negative">{w}</p>{/each}
              <CompareTable slot={best} />
            </div>
          </details>
        {:else if shown?.view === 'compare'}
          <p class="text-[13px]">비교할 장비를 아직 등록하지 않았습니다.</p>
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
