<script lang="ts" module>
  // Drawn for this app on a 24px grid.
  const paths = {
    home: 'M4 11 12 4l8 7v9h-5v-6H9v6H4z',
    items: 'M12 3 20 12 12 21 4 12zM12 8l3.500 4-3.500 4-3.500-4z',
    character: 'M12 4a4 4 0 1 1 0 8 4 4 0 0 1 0-8zM4.500 20c.8-4 3.800-6 7.500-6s6.700 2 7.500 6z',
    trade: 'M4 8.500h15M15 4.500l4 4-4 4M20 15.500H5M9 11.500l-4 4 4 4',
    guide: 'M12 6.500C10 5 7 4.500 4 4.500v13.500c3 0 6 .5 8 2 2-1.500 5-2 8-2V4.500c-3 0-6 .5-8 2zM12 6.500V20',
    settings: 'M4 8h8M17 8h3M4 16h3M12 16h8M14.500 5.500v5M9.500 13.500v5',
    updates: 'M12 4v11M7 10.500l5 5 5-5M4.500 19.500h15',
    menu: 'M4 7h16M4 12h16M4 17h16',
    minimize: 'M6 12h12',
    maximize: 'M6.500 6.500h11v11h-11z',
    close: 'M7 7l10 10M17 7 7 17'
  };
  export type IconName = keyof typeof paths;
</script>

<script lang="ts">
  let { name, size = 22 }: { name: IconName; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="miter" aria-hidden="true">
  <path d={paths[name]} />
</svg>
