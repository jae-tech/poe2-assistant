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
      note = '모두 삭제했습니다.';
    } catch (e) {
      note = String(e);
    }
  }
</script>

<div class="mx-auto flex max-w-[680px] flex-col gap-6 p-6">
  <section>
    <h1 class="title mb-3 text-[22px]">데이터와 개인정보</h1>
    <ul class="list-disc space-y-1 pl-5">
      <li>클립보드는 단축키를 누를 때와 오버레이가 떠 있는 동안 새로 복사할 때만 한 번씩 읽습니다. 아이템이 아닌 내용은 저장하지 않습니다.</li>
      <li>캐릭터, 장비, 저장한 아이템, 기록한 가격은 이 PC에만 저장됩니다.</li>
      <li>저장하지 않은 분석 결과는 앱을 종료하거나 업데이트하면 사라집니다.</li>
      <li>
        게임 로그 파일에서는 레벨업, 사망, 지역 이동, 퀘스트 보상, 전직 패시브 기록만 사용합니다. 채팅을 비롯한 나머지 내용은 저장하지 않습니다.
        <a class="text-accent underline underline-offset-4" href="/settings/game">게임 로그 설정</a>
      </li>
      <li>인터넷은 공식 페이지 접속(게임 시작, 로그인, 캐릭터 불러오기)과 GitHub에서 새 버전을 다운로드할 때만 사용합니다. 캐릭터와 아이템 정보는 전송하지 않습니다.</li>
      <li>로그인 상태는 카카오 페이지가 이 PC에 저장합니다. 앱은 비밀번호와 로그인 정보를 읽지 않습니다.</li>
      <li>게임의 메모리나 네트워크 통신에는 접근하지 않습니다.</li>
    </ul>
  </section>
  <section>
    <h2 class="title mb-1 text-[15px]">데이터 삭제</h2>
    <p class="mb-2 text-[13px] text-muted">캐릭터, 장비, 저장한 아이템, 가격 기록을 모두 삭제합니다. 삭제한 데이터는 복구할 수 없습니다. 카카오 로그인은 유지됩니다.</p>
    <div class="flex items-center gap-2">
      {#if confirming}
        <button class="btn" onclick={wipe}>모두 삭제</button>
        <button class="btn btn-quiet" onclick={() => (confirming = false)}>취소</button>
      {:else}
        <button class="btn" onclick={() => (confirming = true)}>데이터 삭제</button>
      {/if}
      {#if note}<span class="text-[13px] text-muted" role="status">{note}</span>{/if}
    </div>
  </section>
  {#if view}
    <section class="text-[13px] text-muted">
      <p>앱 {view.appVersion}, 옵션 데이터 {view.catalogVersion}, 점수 규칙 {view.rulesVersion}</p>
      <p class="mt-1">Grinding Gear Games, 카카오게임즈와 관련 없는 비공식 도구입니다.</p>
    </section>
  {/if}
</div>
