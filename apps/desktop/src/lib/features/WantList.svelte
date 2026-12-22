<script lang="ts">
  import type { SlotGuide } from '#lib/bindings/SlotGuide.ts';
  import type { Want } from '#lib/bindings/Want.ts';

  let { guide, wants, name, onchange }: {
    guide: SlotGuide;
    wants: Want[];
    name: string;
    onchange: (ids: string[]) => void;
  } = $props();

  const label = (id: string) => wants.find((w) => w.id === id)?.label ?? id;
  const others = $derived(wants.filter((w) => !guide.wants.includes(w.id)));

  function forward(i: number) {
    const ids = [...guide.wants];
    [ids[i - 1], ids[i]] = [ids[i]!, ids[i - 1]!];
    onchange(ids);
  }
</script>

<ol class="flex flex-wrap items-center gap-1.5" aria-label="{name}에서 원하는 옵션, 중요한 순서">
  {#each guide.wants as id, i (id)}
    <li class="flex items-center border border-line bg-well text-[13px]">
      <span class="py-1 pl-2"><span class="mr-1 text-muted">{i + 1}</span>{label(id)}</span>
      {#if i > 0}
        <button class="px-1.5 py-1 text-muted hover:text-text" aria-label="{label(id)} 앞으로 옮기기" title="앞으로 옮기기" onclick={() => forward(i)}>‹</button>
      {/if}
      <button class="px-1.5 py-1 text-muted hover:text-negative" aria-label="{label(id)} 빼기" title="빼기" onclick={() => onchange(guide.wants.filter((w) => w !== id))}>×</button>
    </li>
  {:else}
    <li class="text-[13px] text-muted">정한 옵션이 없어 빌드 유형으로 판단합니다.</li>
  {/each}
  <li>
    <select
      class="field w-auto! py-1! text-[13px]"
      aria-label="{name}에 옵션 더하기"
      value=""
      onchange={(e) => {
        const id = e.currentTarget.value;
        e.currentTarget.value = '';
        if (id) onchange([...guide.wants, id]);
      }}
    >
      <option value="">옵션 더하기</option>
      {#each others as w (w.id)}<option value={w.id}>{w.label}</option>{/each}
    </select>
  </li>
</ol>
