<script lang="ts">
  import { onMount } from 'svelte';
  import { api } from '#lib/api.ts';

  let enabled = $state<boolean | null>(null);
  let error = $state('');

  // Also when the player comes back from Windows' own list of startup apps.
  const load = async () => (enabled = await api.startWithWindows());
  onMount(() => void load());

  async function choose(e: Event & { currentTarget: HTMLInputElement }) {
    const box = e.currentTarget;
    error = '';
    try {
      await api.setStartWithWindows(box.checked);
    } catch (err) {
      error = String(err);
    }
    await load();
    box.checked = enabled ?? false;
  }
</script>

<svelte:window onfocus={() => void load()} />

{#if enabled !== null}
  <div class="mx-auto flex max-w-[680px] flex-col gap-3 p-6">
    <h1 class="title text-[22px]">앱 실행</h1>
    <label class="flex items-start gap-3">
      <input class="mt-1 accent-accent" type="checkbox" checked={enabled} onchange={choose} />
      <span>
        컴퓨터를 켤 때 자동 실행
        <span class="block text-[13px] text-muted">Windows에 로그인하면 창을 열지 않고 트레이에서 시작합니다. 단축키는 바로 쓸 수 있습니다.</span>
      </span>
    </label>
    {#if error}<p class="text-negative" role="alert">{error}</p>{/if}
  </div>
{/if}
