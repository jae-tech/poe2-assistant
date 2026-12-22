<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '#lib/api.ts';
  import type { Hotkeys } from '#lib/bindings/Hotkeys.ts';
  import type { SettingsView } from '#lib/bindings/SettingsView.ts';
  import { shortcutText } from '#lib/shortcut.ts';

  let view = $state<SettingsView | null>(null);
  let note = $state('');
  let error = $state('');

  const keys: [keyof Hotkeys, string, string][] = [
    ['analyze', '복사한 아이템 분석', '클립보드를 한 번 읽고 오버레이를 띄웁니다.'],
    ['compare', '등록 장비와 비교', '같은 동작을 하고 비교표를 먼저 보여줍니다.'],
    ['close', '오버레이 닫기', '']
  ];

  const load = async () => (view = await api.settingsView());
  onMount(() => void load());

  function capture(e: KeyboardEvent, key: keyof Hotkeys) {
    if (e.key === 'Tab') return;
    e.preventDefault();
    const text = shortcutText(e);
    if (text && view) view.settings.hotkeys[key] = text;
  }

  async function save(e: SubmitEvent) {
    e.preventDefault();
    note = error = '';
    try {
      await api.saveSettings($state.snapshot(view!.settings));
      await load();
      note = '저장했습니다.';
    } catch (err) {
      error = String(err);
    }
  }
</script>

{#if view}
  <form class="mx-auto flex max-w-[680px] flex-col gap-6 p-6" onsubmit={save}>
    <section>
      <h1 class="title mb-1 text-[22px]">단축키와 오버레이</h1>
      <p class="mb-4 text-[13px] text-muted">칸을 누르고 원하는 키 조합을 입력하세요. 앱은 게임에 키 입력을 보내지 않습니다.</p>
      <div class="border border-line bg-panel">
        {#each keys as [key, label, help] (key)}
          {const taken = $derived(view.takenHotkeys.includes(view.settings.hotkeys[key]))}
          <label class="flex items-center gap-4 border-t border-line px-4 py-2.5 first:border-0">
            <span class="flex-1">
              {label}
              {#if taken}<span class="block text-[13px] text-negative">다른 프로그램이 쓰고 있습니다. 다른 키로 바꿔 주세요.</span>
              {:else if help}<span class="block text-[13px] text-muted">{help}</span>{/if}
            </span>
            <input class="field w-40 text-center" readonly value={view.settings.hotkeys[key]} onkeydown={(e) => capture(e, key)} />
          </label>
        {/each}
      </div>
    </section>
    <label class="flex items-center gap-4">
      <span class="flex-1">오버레이 배경 진하기</span>
      <input class="w-56 accent-accent" type="range" min="60" max="100" bind:value={view.settings.overlayOpacity} />
      <span class="w-12 text-right">{view.settings.overlayOpacity}%</span>
    </label>
    <p class="text-[13px] text-muted">
      오버레이가 게임 위에 보이지 않으면 게임을 '테두리 없는 창 모드'로 바꿔 주세요. 독점 전체 화면에는 창을 띄울 수 없습니다.
    </p>
    {#if error}<p class="text-negative" role="alert">{error}</p>{/if}
    <div class="flex items-center gap-3">
      <button class="btn btn-main">저장</button>
      {#if note}<span class="text-[13px] text-muted" role="status">{note}</span>{/if}
    </div>
  </form>
{/if}
