<script lang="ts">
  import SectionNav from '#lib/components/SectionNav.svelte';

  let { children } = $props();
  const links = [
    { href: '/guide', label: '퀘스트와 전직 시련' },
    { href: '/guide/bosses', label: '보스 공략' },
    { href: '/guide/chaos', label: '혼돈의 시련 선택지' }
  ];
</script>

<SectionNav label="가이드" {links} />
<main class="min-w-0 flex-1 overflow-y-auto">{@render children()}</main>
