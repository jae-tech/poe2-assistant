<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '#lib/api.ts';
  import type { SettingsView } from '#lib/bindings/SettingsView.ts';

  let view = $state<SettingsView | null>(null);
  let confirming = $state(false);
  let note = $state('');
  onMount(async () => (view = await api.settingsView()));

  async function wipe() {
    confirming = false;
    try {
      await api.deleteRecords();
      note = '모두 지웠습니다.';
    } catch (e) {
      note = String(e);
    }
  }
</script>

<div class="mx-auto flex max-w-[680px] flex-col gap-6 p-6">
  <section>
    <h1 class="title mb-3 text-[22px]">데이터와 개인정보</h1>
    <ul class="list-disc space-y-1 pl-5">
      <li>클립보드는 단축키를 누를 때 한 번만 읽습니다. 계속 지켜보지 않습니다.</li>
      <li>캐릭터, 장비, 저장한 아이템, 기록한 가격은 이 PC에만 저장합니다.</li>
      <li>분석한 아이템은 직접 저장하지 않으면 앱을 종료하거나 업데이트할 때 사라집니다.</li>
      <li>인터넷은 앱의 새 버전을 GitHub에서 확인하고 받을 때만 씁니다. 캐릭터와 아이템 정보는 보내지 않습니다.</li>
      <li>게임 파일과 메모리, 로그인 정보는 읽지 않습니다.</li>
    </ul>
  </section>
  <section>
    <h2 class="title mb-1 text-[15px]">기록 지우기</h2>
    <p class="mb-2 text-[13px] text-muted">모든 캐릭터, 장비, 저장한 아이템, 가격 기록을 지웁니다. 되돌릴 수 없습니다.</p>
    <div class="flex items-center gap-2">
      {#if confirming}
        <button class="btn" onclick={wipe}>모두 지우기</button>
        <button class="btn btn-quiet" onclick={() => (confirming = false)}>취소</button>
      {:else}
        <button class="btn" onclick={() => (confirming = true)}>기록 지우기</button>
      {/if}
      {#if note}<span class="text-[13px] text-muted" role="status">{note}</span>{/if}
    </div>
  </section>
  {#if view}
    <section class="text-[13px] text-muted">
      <p>앱 {view.appVersion}, 옵션 사전 {view.catalogVersion}, 감정 규칙 {view.rulesVersion}</p>
      <p class="mt-1">Grinding Gear Games, 카카오게임즈와 관련 없는 비공식 도구입니다.</p>
    </section>
  {/if}
</div>
