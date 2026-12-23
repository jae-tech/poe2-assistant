<script lang="ts">
  import SectionNav from '#lib/components/SectionNav.svelte';

  let { children } = $props();
  const links = [
    { href: '/settings', label: '단축키와 오버레이' },
    { href: '/settings/startup', label: '앱 실행' },
    { href: '/settings/game', label: '로그인과 게임 연동' },
    { href: '/settings/data', label: '데이터와 개인정보' }
  ];
</script>

<SectionNav label="설정" {links} />
<main class="min-w-0 flex-1 overflow-y-auto">{@render children()}</main>
