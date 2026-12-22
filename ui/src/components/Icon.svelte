<script lang="ts" module>
  export type IconName = 'plus' | 'folder-plus' | 'close' | 'more';
</script>

<script lang="ts">
  /** 線画のアイコン（24x24、線の太さ 1.6）。足すときは、使うものだけを足す。 */
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if name === 'plus'}
    <path d="M12 5v14M5 12h14" />
  {:else if name === 'folder-plus'}
    <path d="M3.5 7a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" /><path d="M12 10.5v5M9.5 13h5" />
  {:else if name === 'close'}
    <path d="M6.5 6.5l11 11M17.5 6.5l-11 11" />
  {:else if name === 'more'}
    <circle cx="5.5" cy="12" r="1" fill="currentColor" /><circle cx="12" cy="12" r="1" fill="currentColor" /><circle cx="18.5" cy="12" r="1" fill="currentColor" />
  {/if}
</svg>
