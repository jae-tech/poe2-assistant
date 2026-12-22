<script lang="ts">
  import { api } from '#lib/api.ts';
  import type { EquipSlot } from '#lib/bindings/EquipSlot.ts';
  import type { Item } from '#lib/bindings/Item.ts';
  import { equipChoices } from '#lib/labels.ts';

  let { item, saved = false }: { item: Item; saved?: boolean } = $props();

  let note = $state<{ raw: string; text: string; bad: boolean } | null>(null);
  // A note belongs to the item it was about.
  const shown = $derived(note?.raw === item.raw ? note : null);

  async function run(work: Promise<void>, done: string) {
    const raw = item.raw;
    try {
      await work;
      note = { raw, text: done, bad: false };
    } catch (e) {
      note = { raw, text: String(e), bad: true };
    }
  }
  const equip = (slot: EquipSlot) => run(api.equip(slot, item.raw), '앱에 등록했습니다. 게임 장비는 바뀌지 않습니다.');
</script>

<div class="flex flex-wrap items-center gap-2">
  {#if item.identified}
    {#each equipChoices(item.class) as [slot, label] (slot)}
      <button class="btn" onclick={() => equip(slot)}>{label}</button>
    {/each}
  {/if}
  {#if !saved}<button class="btn" onclick={() => run(api.saveItem(item.raw), '저장했습니다.')}>아이템 저장</button>{/if}
  {#if shown}<span class="text-[13px] {shown.bad ? 'text-negative' : 'text-muted'}" role="status">{shown.text}</span>{/if}
</div>
