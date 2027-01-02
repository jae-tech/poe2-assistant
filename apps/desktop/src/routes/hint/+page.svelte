<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { Analysis } from '#lib/bindings/Analysis.ts';
  import { asking, price } from '#lib/format.ts';
  import { actionTone, demandTone } from '#lib/labels.ts';

  let a = $state.raw<Analysis | null>(null);
  let picture = $state<string | null>(null);
  let opacity = $state(94);
  let frame = $state<HTMLElement>();
  let showing = false;
  // The recommendation can already be the same words.
  const resale = $derived(a?.resale && a.resale.label !== a.advice.label ? a.resale : null);

  // The window opens only after the new verdict is drawn, so the last item's
  // is never seen.
  let newest = 0;
  async function load() {
    const mine = ++newest;
    const [state, view] = await Promise.all([api.overlayState(), api.settingsView()]);
    const raw = state.analysis?.item.raw;
    // Only one that is on this PC: the verdict does not wait for the internet.
    const kept = raw ? await api.itemPicture(raw, true).catch(() => null) : null;
    // An answer that comes after a newer question is out of date.
    if (mine !== newest) return;
    picture = kept;
    a = state.analysis;
    opacity = view.settings.overlayOpacity;
    await tick();
    showing = frame ? await api.showHint(frame.offsetHeight) : false;
    // For the next time.
    if (raw && !picture) void api.itemPicture(raw).catch(() => null);
  }

  onMount(() => {
    // The window is transparent; only the frame below paints.
    document.documentElement.style.background = 'transparent';
    document.body.style.background = 'transparent';
    const stops = [
      live(() => void load(), 'hint-changed'),
      // Prices and the damage calculation can arrive later.
      live(() => void (showing && load()))
    ];
    return () => stops.forEach((stop) => stop());
  });
</script>

{#if a}
  <div bind:this={frame} class="flow-root border border-bronze px-3 py-2" style="background: color-mix(in srgb, var(--color-base) {opacity}%, transparent)">
    {#if picture}<img class="float-right ml-2 size-12 object-contain" src={picture} alt="" />{/if}
    <p class="flex flex-wrap items-baseline gap-x-2.5">
      <strong class="title text-[20px] leading-tight {actionTone[a.advice.action]}">{a.advice.label}</strong>
      {#if a.advice.speedLoss}<strong class="text-[15px] leading-tight text-negative">{a.advice.speedLoss}</strong>{/if}
      {#if a.advice.resistanceLoss}<strong class="text-[15px] leading-tight text-negative">{a.advice.resistanceLoss}</strong>{/if}
    </p>
    {#if a.advice.reasons.length}<p class="mt-0.5 text-[13px]">{a.advice.reasons[0]}</p>{/if}
    {#if a.advice.losses.length}<p class="text-[13px] text-negative">나빠지는 점: {a.advice.losses.slice(0, 2).join(', ')}</p>{/if}
    {#if resale || a.global || a.listed?.estimate}
      <dl class="mt-1 grid grid-cols-[auto_1fr] gap-x-3 text-[13px]">
        {#if resale}
          <dt class="text-muted">판매 가치</dt>
          <dd class={demandTone[resale.demand]}>{resale.label}</dd>
        {/if}
        {#if a.global}
          <dt class="text-muted">시세</dt>
          <dd>{price(a.global)}</dd>
        {:else if a.listed?.estimate}
          <dt class="text-muted">시세</dt>
          <dd>{asking(a.listed.estimate)}</dd>
        {/if}
      </dl>
    {/if}
  </div>
{/if}
