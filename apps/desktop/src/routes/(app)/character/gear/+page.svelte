<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { CharacterView } from '#lib/bindings/CharacterView.ts';
  import type { EquipSlot } from '#lib/bindings/EquipSlot.ts';
  import ItemPicture from '#lib/features/ItemPicture.svelte';
  import { isJewel, shownSlots } from '#lib/labels.ts';

  let view = $state<CharacterView | null>(null);
  let editing = $state<EquipSlot | null>(null);
  let raw = $state('');
  let error = $state('');
  let changed = $state<{ slot: EquipSlot; label: string; raw: string } | null>(null);

  onMount(() => live(async () => (view = await api.characterView())));

  function edit(slot: EquipSlot) {
    editing = slot;
    raw = error = '';
  }

  function remember(slot: EquipSlot, before: string | null) {
    const label = view?.slots.find((s) => s.slot === slot)?.label ?? '';
    changed = before ? { slot, label, raw: before } : null;
  }
  async function empty(slot: EquipSlot) {
    remember(slot, await api.unequip(slot));
  }
  async function undo() {
    if (changed) await api.equip(changed.slot, changed.raw);
    changed = null;
  }

  async function register(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    try {
      const slot = editing!;
      remember(slot, await api.equip(slot, raw));
      editing = null;
    } catch (err) {
      error = String(err);
    }
  }
</script>

<div class="mx-auto max-w-[860px] p-6">
  <h1 class="title text-[22px]">착용 장비</h1>
  <p class="mb-4 text-[13px] text-muted">
    게임에서 착용 중인 장비를 Ctrl+C로 복사해 등록하세요. 앱에만 저장되며 게임 속 장비는 바뀌지 않습니다.
  </p>
  {#if view && !view.active}
    <p>먼저 <a class="text-accent underline underline-offset-4" href="/character">캐릭터를 등록</a>해 주세요.</p>
  {:else if view}
    {#if changed}
      <p class="mb-3 flex items-center gap-3" role="status">
        {changed.label} 장비를 변경했습니다.
        <button class="btn" onclick={undo}>되돌리기</button>
      </p>
    {/if}
    <div class="border border-line bg-panel">
      {#each shownSlots(view.slots) as s (s.slot)}
        <section class="border-t border-line px-4 py-2.5 first:border-0">
          <div class="flex items-center gap-3">
            <h2 class="w-24 shrink-0 text-[13px] text-muted">{s.label}</h2>
            {#if s.item}<ItemPicture raw={s.item.raw} class="size-14" />{:else}<div class="w-14 shrink-0"></div>{/if}
            <div class="min-w-0 flex-1">
              {#if s.item}
                <span class="title rarity-{s.item.rarity}">{s.item.name ?? s.item.base}</span>
                <span class="ml-1 text-[13px] text-muted">{s.item.name ? s.item.base : ''}</span>
                <p class="text-[13px]">{s.item.mods.flatMap((m) => m.lines.map((l) => l.text)).join(', ')}</p>
              {:else}
                <span class="text-muted">{isJewel(s.slot) ? '등록한 주얼 없음' : '등록한 장비 없음'}</span>
              {/if}
            </div>
            <button class="btn" onclick={() => edit(s.slot)}>{s.item ? '변경' : '등록'}</button>
            {#if s.item}<button class="btn btn-quiet" onclick={() => empty(s.slot)}>등록 해제</button>{/if}
          </div>
          {#if editing === s.slot}
            <form class="mt-2 flex flex-col items-start gap-2" onsubmit={register}>
              <textarea class="field font-mono text-[13px]" rows="6" aria-label="{s.label} 아이템 정보" placeholder="복사한 아이템 정보를 붙여넣으세요" bind:value={raw}></textarea>
              {#if error}<p class="text-[13px] text-negative" role="alert">{error}</p>{/if}
              <div class="flex gap-2">
                <button class="btn btn-main" disabled={!raw.trim()}>등록</button>
                <button class="btn btn-quiet" type="button" onclick={() => (editing = null)}>취소</button>
              </div>
            </form>
          {/if}
        </section>
      {/each}
    </div>
  {/if}
</div>
