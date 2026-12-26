<script lang="ts">
  import SectionNav from '#lib/components/SectionNav.svelte';

  let { children } = $props();
  const links = [
    { href: '/guide', label: '퀘스트와 전직 시련' },
    { href: '/guide/endgame', label: '엔드게임' },
    { href: '/guide/bosses', label: '보스 공략' },
    { href: '/guide/chaos', label: '혼돈의 시련 선택지' },
    { href: '/guide/sekhema', label: '세케마의 시련 방' },
    { href: '/guide/relics', label: '유물 조합' }
  ];
</script>

<SectionNav label="가이드" {links} />
<main class="min-w-0 flex-1 overflow-y-auto">{@render children()}</main>
