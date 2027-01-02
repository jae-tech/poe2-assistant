<script lang="ts">
  import { api } from '#lib/api.ts';
  import type { EquipSlot } from '#lib/bindings/EquipSlot.ts';
  import type { Item } from '#lib/bindings/Item.ts';
  import type { SlotComparison } from '#lib/bindings/SlotComparison.ts';
  import { equipChoices, pricedByListings } from '#lib/labels.ts';

  type Props = {
    item: Item;
    slots?: SlotComparison[];
    saved?: boolean;
    /** Opens the trade site: over the game, unless the app's own window shows it. */
    openTrade?: (raw: string, loose: boolean) => Promise<void>;
  };
  let { item, slots = [], saved = false, openTrade = api.openTrade }: Props = $props();

  type Note = { raw: string; text: string; bad?: boolean; undo?: { slot: EquipSlot; raw: string } };
  let note = $state<Note | null>(null);
  // A note belongs to the item it was about.
  const shown = $derived(note?.raw === item.raw ? note : null);

  async function run(work: () => Promise<Omit<Note, 'raw'>>) {
    const raw = item.raw;
    try {
      note = { raw, ...(await work()) };
    } catch (e) {
      note = { raw, text: String(e), bad: true };
    }
  }
  const equip = (slot: EquipSlot) =>
    run(async () => {
      const before = await api.equip(slot, item.raw);
      // Pressing the button again must not lose the way back.
      if (before === item.raw && shown?.undo?.slot === slot) return shown;
      return before && before !== item.raw
        ? { text: '등록한 장비를 변경했습니다.', undo: { slot, raw: before } }
        : { text: '앱에 등록했습니다. 게임 속 장비는 바뀌지 않습니다.' };
    });
  const undo = (u: { slot: EquipSlot; raw: string }) =>
    run(async () => {
      await api.equip(u.slot, u.raw);
      return { text: '이전 장비로 되돌렸습니다.' };
    });
  const save = () =>
    run(async () => {
      await api.saveItem(item.raw);
      return { text: '저장했습니다.' };
    });
  const addRelic = () =>
    run(async () => {
      await api.addRelics(item.raw);
      return { text: '유물 목록에 추가했습니다. 가이드의 유물 조합에서 볼 수 있습니다.' };
    });
  const trade = (loose = false) =>
    run(async () => {
      await openTrade(item.raw, loose);
      return { text: '' };
    });
  const searchPrice = () =>
    run(async () => {
      await api.searchPrice(item.raw);
      return { text: '' };
    });
  const byName = $derived(item.rarity === 'unique' || item.goods !== null);
</script>

<div class="flex flex-wrap items-center gap-2">
  {#if item.identified}
    {#each equipChoices(item.class, slots) as [slot, label] (slot)}
      <button class="btn" onclick={() => equip(slot)}>{label}</button>
    {/each}
  {/if}
  {#if item.goods === 'relic'}<button class="btn" onclick={addRelic}>유물 목록에 추가</button>{/if}
  {#if pricedByListings(item)}<button class="btn" onclick={searchPrice}>시세 검색</button>{/if}
  {#if item.goods !== 'quest'}<button class="btn" onclick={() => trade()}>{byName ? '거래소에서 보기' : '비슷한 매물 보기'}</button>{/if}
  {#if !byName}<button class="btn" title="매물이 적을 때 수치와 옵션 수를 낮춰 찾습니다." onclick={() => trade(true)}>넓은 조건으로 보기</button>{/if}
  {#if !saved}<button class="btn" onclick={save}>아이템 저장</button>{/if}
  {#if shown}<span class="text-[13px] {shown.bad ? 'text-negative' : 'text-muted'}" role="status">{shown.text}</span>{/if}
  {#if shown?.undo}
    {const last = $derived(shown.undo)}
    <button class="btn" onclick={() => undo(last)}>되돌리기</button>
  {/if}
</div>
