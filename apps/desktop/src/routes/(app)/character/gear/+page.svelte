<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { CharacterView } from '#lib/bindings/CharacterView.ts';
  import type { EquipSlot } from '#lib/bindings/EquipSlot.ts';
  import WornGear from '#lib/features/WornGear.svelte';
  import WornItem from '#lib/features/WornItem.svelte';
  import { isJewel, shownSlots } from '#lib/labels.ts';

  let view = $state<CharacterView | null>(null);
  let selected = $state<EquipSlot | null>(null);
  let editing = $state(false);
  let raw = $state('');
  let error = $state('');
  let changed = $state<{ slot: EquipSlot; label: string; raw: string } | null>(null);

  const slots = $derived(view ? shownSlots(view.slots) : []);
  const shown = $derived(slots.find((s) => s.slot === selected));

  onMount(() => live(async () => (view = await api.characterView())));

  function select(slot: EquipSlot) {
    if (slot !== selected) stopEditing();
    selected = slot;
  }
  function stopEditing() {
    editing = false;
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
      const slot = selected!;
      remember(slot, await api.equip(slot, raw));
      stopEditing();
    } catch (err) {
      error = String(err);
    }
  }
</script>

<div class="mx-auto max-w-[1080px] p-6">
  <h1 class="title text-[22px]">착용 장비</h1>
  <p class="mb-4 text-[13px] text-muted">
    게임에서 착용 중인 장비를 Ctrl+C로 복사한 뒤 부위를 클릭해 등록하세요. 앱에만 저장되며 게임 속 장비는 바뀌지 않습니다.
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
    <div class="flex items-start gap-4">
      <WornGear {slots} {selected} onselect={select} />
      <section class="panel sticky top-6 min-w-0 flex-1" aria-label="아이템 정보">
        {#if shown}
          <h2 class="mb-2 text-[13px] text-muted">{shown.label}</h2>
          {#if shown.item}<WornItem item={shown.item} />{/if}
          {#if shown.covered && !editing}
            <p class="mb-3">양손 무기를 착용 중이라 비워 두는 부위입니다.</p>
            <button class="btn btn-quiet" onclick={() => (editing = true)}>그래도 등록</button>
          {:else if editing || !shown.item}
            {#if !shown.item}
              <p class="mb-2">{isJewel(shown.slot) ? '등록한 주얼이 없습니다.' : '등록한 장비가 없습니다.'}</p>
            {/if}
            <form class="mt-3 flex flex-col items-start gap-2" onsubmit={register}>
              <textarea class="field font-mono text-[13px]" rows="6" aria-label="{shown.label} 아이템 정보" placeholder="복사한 아이템 정보를 붙여넣으세요" bind:value={raw}></textarea>
              {#if error}<p class="text-[13px] text-negative" role="alert">{error}</p>{/if}
              <div class="flex gap-2">
                <button class="btn btn-main" disabled={!raw.trim()}>등록</button>
                {#if shown.item || shown.covered}<button class="btn btn-quiet" type="button" onclick={stopEditing}>취소</button>{/if}
              </div>
            </form>
          {:else}
            {const slot = $derived(shown.slot)}
            <div class="mt-3 flex gap-2 border-t border-line pt-3">
              <button class="btn" onclick={() => (editing = true)}>변경</button>
              <button class="btn btn-quiet" onclick={() => empty(slot)}>등록 해제</button>
            </div>
          {/if}
        {:else}
          <p class="text-muted">장비를 클릭하면 정보가 표시됩니다.</p>
        {/if}
      </section>
    </div>
  {/if}
</div>
