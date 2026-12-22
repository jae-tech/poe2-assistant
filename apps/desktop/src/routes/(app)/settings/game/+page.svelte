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
    { off: '', missing: '게임 기록 파일을 찾지 못했습니다.', noCharacter: '기록에 아직 레벨업이 없습니다.', found: '캐릭터를 찾았습니다.' }[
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
      signIn = '이 앱에 남아 있던 카카오 로그인을 지웠습니다.';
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
      note = '저장했습니다. 몇 초 안에 반영됩니다.';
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
        한 번 로그인해 두면 홈의 '게임 시작'이 로그인부터 스타터 실행까지 이어서 합니다. 로그인할 때 카카오 화면에서
        '간편로그인 정보 저장'을 켜 주세요. 다음에도 비밀번호 없이 들어갑니다.
      </p>
      <p class="text-[13px] text-muted">비밀번호는 카카오 페이지에만 입력하며 앱은 읽거나 저장하지 않습니다. 저장된 계정이 여럿이면 목록의 첫 번째 계정으로 들어갑니다.</p>
      <div class="flex items-center gap-3">
        <button class="btn btn-main" type="button" onclick={open}>로그인해 두기</button>
        <button class="btn" type="button" onclick={forget}>로그인 지우기</button>
        {#if signIn}<span class="text-[13px] text-muted" role="status">{signIn}</span>{/if}
      </div>
      <label class="flex items-start gap-3">
        <input class="mt-1 accent-accent" type="checkbox" bind:checked={view.settings.confirmPc} />
        <span>
          지정 PC 확인 안내도 자동으로 누르기
          <span class="block text-[13px] text-muted">
            이 PC의 정보를 수집한다는 안내에 매번 대신 동의합니다. 새 PC 등록과 본인 인증은 언제나 직접 합니다.
          </span>
        </span>
      </label>
      <p class="text-[13px] text-negative">
        버튼을 대신 누르는 것을 카카오게임즈가 허용하는지는 확인되지 않았습니다. 계정이 제재될 수 있습니다.
      </p>
    </section>

    <section class="flex flex-col gap-3">
      <h2 class="title text-[17px]">게임 속 캐릭터 보기</h2>
      <AccountRead />
      <label class="flex items-start gap-3">
        <input class="mt-1 accent-accent" type="checkbox" bind:checked={view.settings.followLog} />
        <span>
          게임 기록에서 캐릭터 불러오기
          <span class="block text-[13px] text-muted">
            게임이 남기는 기록 파일에서 이름, 직업, 레벨을 읽습니다. 장비는 계정에서 불러옵니다.
          </span>
        </span>
      </label>
      <label class="label">
        게임이 설치된 폴더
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
