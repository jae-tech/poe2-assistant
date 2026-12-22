<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { CharacterView } from '#lib/bindings/CharacterView.ts';
  import type { EquipSlot } from '#lib/bindings/EquipSlot.ts';

  let view = $state<CharacterView | null>(null);
  let editing = $state<EquipSlot | null>(null);
  let raw = $state('');
  let error = $state('');

  onMount(() => live(async () => (view = await api.characterView())));

  function edit(slot: EquipSlot) {
    editing = slot;
    raw = error = '';
  }

  async function register(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    try {
      await api.equip(editing!, raw);
      editing = null;
    } catch (err) {
      error = String(err);
    }
  }
</script>

<div class="mx-auto max-w-[860px] p-6">
  <h1 class="title text-[22px]">착용 장비</h1>
  <p class="mb-4 text-[13px] text-muted">
    게임에서 끼고 있는 장비를 Ctrl+C로 복사해 등록하세요. 앱에만 기록되고 게임 장비는 바뀌지 않습니다.
  </p>
  {#if view && !view.active}
    <p>먼저 <a class="text-accent underline underline-offset-4" href="/character">캐릭터를 등록</a>해 주세요.</p>
  {:else if view}
    <div class="border border-line bg-panel">
      {#each view.slots as s (s.slot)}
        <section class="border-t border-line px-4 py-2.5 first:border-0">
          <div class="flex items-baseline gap-3">
            <h2 class="w-24 shrink-0 text-[13px] text-muted">{s.label}</h2>
            <div class="min-w-0 flex-1">
              {#if s.item}
                <span class="title rarity-{s.item.rarity}">{s.item.name ?? s.item.base}</span>
                <span class="ml-1 text-[13px] text-muted">{s.item.name ? s.item.base : ''}</span>
                <p class="text-[13px]">{s.item.mods.flatMap((m) => m.lines.map((l) => l.text)).join(', ')}</p>
              {:else}
                <span class="text-muted">비어 있음</span>
              {/if}
            </div>
            <button class="btn" onclick={() => edit(s.slot)}>{s.item ? '바꾸기' : '등록'}</button>
            {#if s.item}<button class="btn btn-quiet" onclick={() => api.unequip(s.slot)}>비우기</button>{/if}
          </div>
          {#if editing === s.slot}
            <form class="mt-2 flex flex-col items-start gap-2" onsubmit={register}>
              <textarea class="field font-mono text-[13px]" rows="6" aria-label="{s.label} 아이템 글" placeholder="복사한 아이템 글을 붙여넣으세요" bind:value={raw}></textarea>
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
