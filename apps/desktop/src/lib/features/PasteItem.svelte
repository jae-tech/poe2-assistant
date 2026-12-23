<script lang="ts">
  import { api } from '#lib/api.ts';
  import type { Analysis } from '#lib/bindings/Analysis.ts';

  let { ondone }: { ondone: (a: Analysis) => void } = $props();
  let raw = $state('');
  let error = $state('');

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    error = '';
    try {
      const done = await api.analyzeText(raw);
      raw = '';
      ondone(done);
    } catch (err) {
      error = String(err);
    }
  }
</script>

<form class="flex flex-col items-start gap-2" onsubmit={submit}>
  <label class="label w-full">
    아이템 정보
    <textarea class="field font-mono text-[13px]" rows="10" bind:value={raw} placeholder="게임에서 Ctrl+C로 복사한 아이템 정보를 붙여넣으세요"></textarea>
  </label>
  {#if error}<p class="text-[13px] text-negative" role="alert">{error}</p>{/if}
  <button class="btn btn-main" disabled={!raw.trim()}>분석</button>
</form>
