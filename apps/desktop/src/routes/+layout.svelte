<script lang="ts">
  import 'pretendard/dist/web/variable/pretendardvariable-dynamic-subset.css';
  import '@fontsource/noto-serif-kr/600.css';
  import '../app.css';

  let { children } = $props();
</script>

{@render children()}
