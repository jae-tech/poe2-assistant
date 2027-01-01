<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { Hotkeys } from '#lib/bindings/Hotkeys.ts';
  import type { Outcome } from '#lib/bindings/Outcome.ts';
  import type { SettingsView } from '#lib/bindings/SettingsView.ts';
  import { shortcutText } from '#lib/shortcut.ts';

  let view = $state<SettingsView | null>(null);
  let note = $state('');
  let error = $state('');

  const keys: [keyof Hotkeys, string, string][] = [
    ['analyze', '아이템 분석', '마우스를 올린 아이템을 복사하고 분석해 오버레이로 보여줍니다. 오버레이가 떠 있으면 복사만 해도 바뀝니다.'],
    ['compare', '착용 장비와 비교', '마우스를 올린 아이템을 복사하고 분석해 비교표부터 보여줍니다.'],
    ['trade', '거래소에서 비슷한 매물 보기', '마우스를 올린 아이템을 복사하고 비슷한 매물을 게임 위에 거래소 창으로 띄웁니다.'],
    ['trial', '혼돈의 시련 선택지 읽기', '마우스가 있는 모니터를 한 번 캡처해 선택지를 읽고 비교합니다.'],
    ['stash', '창고 전체 분석', '공개한 창고 탭의 아이템을 거래소에서 모두 불러와 판단하고, 앱 창에 결과를 보여줍니다.'],
    ['close', '오버레이와 거래소 창 닫기', ''],
    ['clickThrough', '오버레이 클릭 통과', '오버레이가 떠 있을 때 누르면 클릭이 게임에 전달됩니다. 다시 누르면 해제됩니다.']
  ];

  const load = async () => (view = await api.settingsView());
  onMount(() => void load());
  // Only this changes while the page is open. The rest may be half filled in.
  onMount(() => live(async () => {
    const { light } = await api.settingsView();
    if (view) view.light = light;
  }));

  const lightNotes: Record<Outcome, string> = {
    working: '이 PC에서 정상적으로 작동합니다.',
    hdr: '모니터가 HDR 모드여서 조절하지 않았습니다. Windows 디스플레이 설정에서 HDR을 끄면 작동합니다.',
    refused: 'Windows나 그래픽 드라이버가 밝기 변경을 받지 않아 조절하지 못했습니다.',
    unseen: "게임 화면이 검게만 읽혀 조절하지 못했습니다. 게임 화면 설정을 '테두리 없는 창 모드'로 변경해 주세요."
  };

  function capture(e: KeyboardEvent, key: keyof Hotkeys) {
    if (e.key === 'Tab') return;
    e.preventDefault();
    const text = shortcutText(e);
    if (text && view) view.settings.hotkeys[key] = text;
  }

  async function reset() {
    note = error = '';
    try {
      await api.resetOverlay();
      note = '오버레이를 처음 위치와 크기로 되돌렸습니다.';
    } catch (err) {
      error = String(err);
    }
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
      <p class="mb-4 text-[13px] text-muted">입력란을 클릭한 다음 원하는 키를 누르세요. F2처럼 F키만 지정한 단축키는 게임 화면이 맨 앞에 있을 때만 작동합니다. 앱이 게임에 키 입력을 보내는 일은 없습니다.</p>
      <div class="border border-line bg-panel">
        {#each keys as [key, label, help] (key)}
          {const taken = $derived(view.takenHotkeys.includes(view.settings.hotkeys[key]))}
          <label class="flex items-center gap-4 border-t border-line px-4 py-2.5 first:border-0">
            <span class="flex-1">
              {label}
              {#if taken}<span class="block text-[13px] text-negative">다른 프로그램에서 사용 중입니다. 다른 키로 변경해 주세요.</span>
              {:else if help}<span class="block text-[13px] text-muted">{help}</span>{/if}
            </span>
            <input class="field w-40 text-center" readonly value={view.settings.hotkeys[key]} onkeydown={(e) => capture(e, key)} />
          </label>
        {/each}
      </div>
    </section>
    <label class="flex items-start gap-3">
      <input class="mt-1 accent-accent" type="checkbox" bind:checked={view.settings.copyHint} />
      <span>
        복사하면 마우스 옆에 바로 표시
        <span class="block text-[13px] text-muted">
          게임에서 아이템을 Ctrl+C로 복사하면 추천, 판매 가치, 시세가 마우스 옆에 나타나고, 마우스를 옮기면 사라집니다. 오버레이가 떠 있으면 오버레이에 표시됩니다.
        </span>
      </span>
    </label>
    <label class="flex items-start gap-3">
      <input class="mt-1 accent-accent" type="checkbox" bind:checked={view.settings.copyPrice} />
      <span>
        복사한 아이템 정보에 시세 추가
        <span class="block text-[13px] text-muted">
          게임에서 Ctrl+C로 복사한 글의 맨 아래에 poe.ninja 시세를 한 줄 덧붙입니다. 고유 아이템, 화폐류, 서판만 해당하며, 희귀 장비는 시세가 없어 그대로 둡니다.
        </span>
      </span>
    </label>
    <div>
      <label class="flex items-start gap-3">
        <input class="mt-1 accent-accent" type="checkbox" bind:checked={view.settings.autoLight} />
        <span>
          맵 밝기에 맞춰 화면 밝기 자동 조절
          <span class="block text-[13px] text-muted">
            어두운 맵에서는 화면을 밝게, 눈부신 맵에서는 조금 어둡게 바꿉니다. 게임 위에 겹쳐 보는 지도도 함께 바뀝니다. 게임이 맨 앞에 있는 동안 1초에 한 번 화면 밝기만 확인하며, 화면은 저장하지 않습니다. 다른 창으로 나가면 원래 밝기로 돌아갑니다.
          </span>
        </span>
      </label>
      {#if view.settings.autoLight}
        <label class="mt-3 flex items-center gap-4 pl-7">
          <span class="flex-1">조절 강도</span>
          <input class="w-56 accent-accent" type="range" min="10" max="100" step="5" bind:value={view.settings.lightStrength} />
          <span class="w-12 text-right">{view.settings.lightStrength}%</span>
        </label>
        {#if view.light}
          <p class="mt-2 pl-7 text-[13px] {view.light === 'working' ? 'text-muted' : 'text-negative'}">{lightNotes[view.light]}</p>
        {/if}
      {/if}
    </div>
    <label class="flex items-start gap-3">
      <input class="mt-1 accent-accent" type="checkbox" bind:checked={view.settings.mapGuide} />
      <span>
        지도에 열린 길 표시
        <span class="block text-[13px] text-muted">
          게임에서 지도를 크게 펼치면 아직 가지 않은 열린 길에 표시를 붙이고, 가장 가까운 쪽을 화살표로 가리킵니다. 가까운 순서는 직선거리 기준입니다. 게임이 맨 앞에 있는 동안 화면을 계속 확인하며, 화면은 저장하지 않습니다.
        </span>
        <span class="block text-[13px] text-negative">키를 누르지 않아도 화면을 계속 읽는 방식은 게임사 규칙에 어긋나 계정 제재 위험이 있습니다.</span>
      </span>
    </label>
    <label class="flex items-center gap-4">
      <span class="flex-1">오버레이 배경 불투명도</span>
      <input class="w-56 accent-accent" type="range" min="70" max="100" bind:value={view.settings.overlayOpacity} />
      <span class="w-12 text-right">{view.settings.overlayOpacity}%</span>
    </label>
    <p class="text-[13px] text-muted">
      오버레이가 보이지 않으면 게임 화면 설정을 '테두리 없는 창 모드'로 변경해 주세요. 전체 화면 모드에서는 오버레이를 표시할 수 없습니다.
    </p>
    <div class="flex items-center gap-4">
      <span class="flex-1">
        오버레이 위치와 크기
        <span class="block text-[13px] text-muted">오버레이의 위쪽 막대로 옮기고, 아래쪽 양 모서리로 크기를 조절합니다.</span>
      </span>
      <button type="button" class="btn" onclick={reset}>초기화</button>
    </div>
    {#if error}<p class="text-negative" role="alert">{error}</p>{/if}
    <div class="flex items-center gap-3">
      <button class="btn btn-main">저장</button>
      {#if note}<span class="text-[13px] text-muted" role="status">{note}</span>{/if}
    </div>
  </form>
{/if}
