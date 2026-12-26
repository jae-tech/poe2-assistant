<script lang="ts">
  import 'pretendard/dist/web/variable/pretendardvariable-dynamic-subset.css';
  import '@fontsource/noto-serif-kr/600.css';
  import '../app.css';

  import { noteProblem } from '#lib/api.ts';

  let { children } = $props();

  function failed(e: Event) {
    if (e instanceof ErrorEvent) noteProblem(`${location.pathname}: ${e.error?.stack ?? e.message}`);
  }
  // Failed commands are noted where they are called, and reject with a string.
  function rejected({ reason }: PromiseRejectionEvent) {
    if (reason instanceof Error) noteProblem(`${location.pathname}: ${reason.stack ?? reason}`);
  }
</script>

<svelte:window onerror={failed} onunhandledrejection={rejected} />

{@render children()}
