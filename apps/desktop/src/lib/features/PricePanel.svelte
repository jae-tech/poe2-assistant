<script lang="ts">
  import { api } from '#lib/api.ts';
  import type { Analysis } from '#lib/bindings/Analysis.ts';
  import type { PriceKind } from '#lib/bindings/PriceKind.ts';
  import type { PriceObservation } from '#lib/bindings/PriceObservation.ts';
  import { num, price, when } from '#lib/format.ts';

  let { data, league = '' }: { data: Analysis; league?: string } = $props();

  const kinds: Record<PriceKind, string> = { asking: '판매 희망가', sold: '실제 거래가' };
  let open = $state(false);
  let kind = $state<PriceKind>('asking');
  let amount = $state<number | null>(null);
  let currency = $state('엑잘티드 오브');
  let typedLeague = $state<string | null>(null);
  let error = $state('');
  let list = $state<PriceObservation[]>([]);

  $effect(() => {
    // Also reruns after an entry was added, because `data` is loaded again.
    api.prices(data.itemKey).then((l) => (list = l));
  });

  async function add(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    try {
      await api.addPrice({ itemKey: data.itemKey, kind, amount: amount ?? 0, currency, league: typedLeague ?? league });
      amount = null;
      open = false;
    } catch (err) {
      error = String(err);
    }
  }
</script>

{#if data.global}
  {const g = $derived(data.global)}
  <p class="title text-[20px] leading-tight">{price(g)}</p>
  <p class="mb-2 text-[13px] text-muted">
    글로벌 시세, {g.league}{g.listings !== null ? `, 매물 ${g.listings}개` : ''}
    <span class="block text-[12px]">poe.ninja, {when(g.at)}</span>
  </p>
{/if}
{#if data.global && data.market.status === 'unknown'}
  <!-- The global price says enough until the player notes one. -->
{:else if data.market.status === 'unknown'}
  {const rolled = $derived(data.item.rarity === 'rare' || data.item.rarity === 'magic')}
  <p class="title text-[20px] text-muted">{rolled ? '시세 판단 보류' : '시세 정보 없음'}</p>
  {#if rolled}<p class="mt-1 text-[13px]">옵션에 따라 가격이 달라 시세를 알 수 없습니다.</p>{/if}
  <p class="mt-1 text-[13px]">거래소에서 확인한 가격을 기록하면 여기에 표시됩니다.</p>
{:else}
  {#each data.market.summaries as s (s.kind + s.currency + s.league)}
    <div class="mb-2">
      <p class="title text-[20px] leading-tight">
        {s.count > 1 ? `${num(s.low)}~${num(s.high)}` : num(s.median)}
        <span class="font-body text-[14px] font-normal">{s.currency}</span>
      </p>
      <p class="text-[13px] text-muted">
        {kinds[s.kind]}, {s.league}, 직접 기록 {s.count}건{s.count > 1 ? `, 중앙값 ${num(s.median)}` : ''}
      </p>
      <p class="text-[12px] text-muted">마지막 기록 {when(s.latestAt)}</p>
    </div>
  {/each}
{/if}

{#if open}
  <form class="mt-3 grid grid-cols-2 gap-2" onsubmit={add}>
    <label class="label">가격<input class="field" type="number" min="0" step="any" required bind:value={amount} /></label>
    <label class="label">화폐<input class="field" required maxlength="60" bind:value={currency} /></label>
    <label class="label">종류
      <select class="field" bind:value={kind}>
        {#each Object.entries(kinds) as [id, label] (id)}<option value={id}>{label}</option>{/each}
      </select>
    </label>
    <label class="label">리그
      <input class="field" required maxlength="60" value={typedLeague ?? league} oninput={(e) => (typedLeague = e.currentTarget.value)} />
    </label>
    {#if error}<p class="col-span-2 text-[13px] text-negative" role="alert">{error}</p>{/if}
    <div class="col-span-2 flex gap-2">
      <button class="btn btn-main">가격 기록</button>
      <button class="btn btn-quiet" type="button" onclick={() => (open = false)}>취소</button>
    </div>
  </form>
{:else}
  <button class="btn mt-3" onclick={() => (open = true)}>가격 기록</button>
{/if}

{#if list.length}
  <details class="mt-3 text-[13px]">
    <summary class="cursor-pointer text-muted">기록한 가격 {list.length}건</summary>
    {#each list as p (p.id)}
      <p class="flex items-center gap-2">
        {num(p.amount)} {p.currency}, {when(p.observedAt)}
        <button class="btn btn-quiet ml-auto px-2 py-0" onclick={() => api.deletePrice(p.id)}>삭제</button>
      </p>
    {/each}
  </details>
{/if}
