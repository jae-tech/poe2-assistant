<script lang="ts">
  import { onMount } from 'svelte';
  import { api, live } from '#lib/api.ts';
  import type { GlossaryView } from '#lib/bindings/GlossaryView.ts';
  import type { SettingsView } from '#lib/bindings/SettingsView.ts';

  let view = $state<SettingsView | null>(null);
  let confirming = $state(false);
  let note = $state('');
  onMount(async () => (view = await api.settingsView()));

  let glossary = $state.raw<GlossaryView | null>(null);
  let glossaryError = $state('');
  onMount(() => live(async () => (glossary = await api.glossaryView())));

  async function change(work: () => Promise<void>) {
    glossaryError = '';
    try {
      await work();
    } catch (e) {
      glossaryError = String(e);
    }
  }

  async function pick(e: Event & { currentTarget: HTMLInputElement }) {
    const input = e.currentTarget;
    const file = input.files?.[0];
    if (file) await change(async () => api.importGlossary(await file.text()));
    // The same file can be picked again after it changed.
    input.value = '';
  }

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
      <li>클립보드는 단축키를 누를 때, 그리고 게임 화면에서나 오버레이가 떠 있는 동안 새로 복사할 때만 한 번씩 읽습니다. 아이템이 아닌 내용은 저장하지 않습니다.</li>
      <li>캐릭터, 장비, 저장한 아이템, 기록한 가격은 이 PC에만 저장됩니다.</li>
      <li>저장하지 않은 분석 결과는 앱을 종료하거나 업데이트하면 사라집니다.</li>
      <li>
        게임 로그 파일에서는 레벨업, 사망, 지역 이동, 퀘스트 보상, 전직 패시브 기록만 사용합니다. 채팅을 비롯한 나머지 내용은 저장하지 않습니다.
        <a class="text-accent underline underline-offset-4" href="/settings/game">게임 로그 설정</a>
      </li>
      <li>인터넷은 공식 페이지 접속(게임 시작, 로그인, 캐릭터 불러오기), poe.ninja 시세 확인, 아이템 이미지와 새 버전 다운로드에만 사용합니다. 캐릭터 정보와 아이템 옵션은 전송하지 않습니다.</li>
      <li>아이템 이미지는 처음 볼 때 한 번만 다운로드해 이 PC에 저장합니다.</li>
      <li>로그인 상태는 카카오 페이지가 이 PC에 저장합니다. 앱은 비밀번호와 로그인 정보를 읽지 않습니다.</li>
      <li>게임의 메모리나 네트워크 통신에는 접근하지 않습니다.</li>
    </ul>
  </section>
  <section>
    <h2 class="title mb-1 text-[15px]">한영 용어집</h2>
    <p class="mb-2 text-[13px] text-muted">게임에서 추출한 용어집(poe2-glossary.json)을 불러오면 한국어 아이템의 옵션과 이름을 더 정확하게 인식합니다. 파일은 이 PC에만 저장됩니다.</p>
    {#if glossary}
      <p class="mb-2">{glossary.made} 추출, 이름 {glossary.names.toLocaleString()}개, 옵션 {glossary.stats.toLocaleString()}개</p>
    {/if}
    <div class="flex items-center gap-2">
      <label class="btn inline-block cursor-pointer focus-within:outline-2 focus-within:outline-offset-2 focus-within:outline-accent">
        {glossary ? '다른 용어집 불러오기' : '용어집 불러오기'}
        <input class="sr-only" type="file" accept=".json" onchange={pick} />
      </label>
      {#if glossary}
        <button class="btn btn-quiet" onclick={() => change(api.removeGlossary)}>용어집 삭제</button>
      {/if}
    </div>
    {#if glossaryError}<p class="mt-2 text-[13px]" role="alert">{glossaryError}</p>{/if}
  </section>
  <section>
    <h2 class="title mb-1 text-[15px]">데이터 삭제</h2>
    <p class="mb-2 text-[13px] text-muted">캐릭터, 장비, 저장한 아이템, 가격 기록을 모두 삭제합니다. 삭제한 데이터는 복구할 수 없습니다. 카카오 로그인과 용어집은 유지됩니다.</p>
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
