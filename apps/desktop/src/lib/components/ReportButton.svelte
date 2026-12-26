<script lang="ts">
  import { copyReport } from '#lib/report.ts';

  let { class: look = '' }: { class?: string } = $props();

  const texts = { idle: '문제 알리기', busy: '복사 중', done: '복사됨', failed: '복사 실패' };
  let status = $state<keyof typeof texts>('idle');

  async function run() {
    status = 'busy';
    try {
      await copyReport();
      status = 'done';
    } catch {
      status = 'failed';
    }
    setTimeout(() => (status = 'idle'), 4000);
  }
</script>

<button
  class="h-full whitespace-nowrap hover:bg-active hover:text-text {status === 'done' ? 'text-positive!' : status === 'failed' ? 'text-negative!' : ''} {look}"
  title="이 창의 화면, 앱 버전, 오류 기록을 이미지로 복사합니다. Claude 채팅에 Ctrl+V로 붙여넣으세요."
  disabled={status !== 'idle'}
  onclick={run}><span role="status">{texts[status]}</span></button
>
