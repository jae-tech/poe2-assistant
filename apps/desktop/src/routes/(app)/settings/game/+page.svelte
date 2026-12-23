<script lang="ts">
  import { onMount } from 'svelte';
  import AccountRead from '#lib/features/AccountRead.svelte';
  import { api, live } from '#lib/api.ts';
  import type { GameView } from '#lib/bindings/GameView.ts';
  import type { SettingsView } from '#lib/bindings/SettingsView.ts';

  let view = $state<SettingsView | null>(null);
  let game = $state<GameView | null>(null);
  let note = $state('');
  let error = $state('');
  let signIn = $state('');

  onMount(() => {
    void api.settingsView().then((v) => (view = v));
    return live(async () => (game = await api.gameView()), 'game-changed');
  });

  const logText = $derived(
    { off: '', missing: '게임 로그 파일을 찾지 못했습니다.', noCharacter: '게임 로그에 아직 레벨업 기록이 없습니다.', found: '캐릭터를 찾았습니다.' }[
      game?.log ?? 'off'
    ]
  );

  async function open() {
    try {
      await api.openSignIn();
      signIn = '';
    } catch (e) {
      signIn = String(e);
    }
  }
  async function forget() {
    try {
      await api.forgetSignIn();
      signIn = '앱에 저장된 카카오 로그인 정보를 삭제했습니다.';
    } catch (e) {
      signIn = String(e);
    }
  }
  async function save(e: SubmitEvent) {
    e.preventDefault();
    note = error = '';
    try {
      await api.saveSettings($state.snapshot(view!.settings));
      view = await api.settingsView();
      note = '저장했습니다. 잠시 후 적용됩니다.';
    } catch (err) {
      error = String(err);
    }
  }
</script>

{#if view}
  <form class="mx-auto flex max-w-[680px] flex-col gap-8 p-6" onsubmit={save}>
    <section class="flex flex-col gap-3">
      <h1 class="title text-[22px]">카카오 로그인</h1>
      <p>
        한 번 로그인하면 홈에서 '게임 시작'을 누를 때 로그인부터 스타터 실행까지 자동으로 진행됩니다. 로그인할 때 카카오 화면에서
        '간편로그인 정보 저장'을 켜면 다음부터 비밀번호 없이 로그인됩니다.
      </p>
      <p class="text-[13px] text-muted">비밀번호는 카카오 페이지에만 입력되며 앱은 읽거나 저장하지 않습니다. 저장된 계정이 여러 개면 첫 번째 계정으로 로그인합니다.</p>
      <div class="flex items-center gap-3">
        <button class="btn btn-main" type="button" onclick={open}>카카오 로그인</button>
        <button class="btn" type="button" onclick={forget}>로그인 정보 삭제</button>
        {#if signIn}<span class="text-[13px] text-muted" role="status">{signIn}</span>{/if}
      </div>
      <label class="flex items-start gap-3">
        <input class="mt-1 accent-accent" type="checkbox" bind:checked={view.settings.confirmPc} />
        <span>
          지정 PC 확인 안내에 자동으로 동의
          <span class="block text-[13px] text-muted">
            PC 정보 수집 안내가 나올 때마다 자동으로 동의합니다. 새 PC 등록과 본인 인증은 직접 해야 합니다.
          </span>
        </span>
      </label>
      <p class="text-[13px] text-negative">
        카카오게임즈가 버튼 자동 클릭을 허용하는지는 확인되지 않았으며, 계정이 제재될 수 있습니다.
      </p>
    </section>

    <section class="flex flex-col gap-3">
      <h2 class="title text-[17px]">캐릭터 자동 등록</h2>
      <AccountRead />
      <label class="flex items-start gap-3">
        <input class="mt-1 accent-accent" type="checkbox" bind:checked={view.settings.followLog} />
        <span>
          게임 로그에서 캐릭터 불러오기
          <span class="block text-[13px] text-muted">
            게임 로그 파일에서 이름, 직업, 레벨과 받은 퀘스트 보상을 읽습니다. 장비는 계정에서 불러옵니다.
          </span>
        </span>
      </label>
      <label class="label">
        게임 설치 폴더
        <input class="field" placeholder="비워 두면 자동으로 찾습니다" disabled={!view.settings.followLog} bind:value={view.settings.gameFolder} />
      </label>
      {#if logText}<p class="text-[13px] {game?.log === 'missing' ? 'text-negative' : 'text-muted'}">{logText}</p>{/if}
    </section>

    {#if error}<p class="text-negative" role="alert">{error}</p>{/if}
    <div class="flex items-center gap-3">
      <button class="btn btn-main">저장</button>
      {#if note}<span class="text-[13px] text-muted" role="status">{note}</span>{/if}
    </div>
  </form>
{/if}
