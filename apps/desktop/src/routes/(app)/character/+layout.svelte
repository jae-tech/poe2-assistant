<script lang="ts">
  import SectionNav from '#lib/components/SectionNav.svelte';

  let { children } = $props();
  const links = [
    { href: '/character', label: '능력치와 목표' },
    { href: '/character/gear', label: '착용 장비' },
    { href: '/character/best', label: '부위별 최고 옵션' },
    { href: '/character/build', label: '빌드 파일' },
    { href: '/character/passives', label: '찍은 패시브' }
  ];
</script>

<SectionNav label="캐릭터" {links} />
<main class="min-w-0 flex-1 overflow-y-auto">{@render children()}</main>
