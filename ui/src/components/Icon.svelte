<script lang="ts" module>
  export type IconName = 'compose' | 'folder-plus' | 'close' | 'more';
</script>

<script lang="ts">
  /** 線画のアイコン（24x24、線の太さ 1.6）。足すときは、使うものだけを足す。 */
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  {#if name === 'compose'}
    <path d="M12.5 5H6a2 2 0 0 0-2 2v11a2 2 0 0 0 2 2h11a2 2 0 0 0 2-2v-6.5" /><path d="M18 3.9a1.7 1.7 0 0 1 2.4 2.4l-8.6 8.6-3.2.8.8-3.2z" />
  {:else if name === 'folder-plus'}
    <path d="M3.5 7a2 2 0 0 1 2-2h4l2 2.5h7a2 2 0 0 1 2 2V17a2 2 0 0 1-2 2h-13a2 2 0 0 1-2-2z" /><path d="M12 10.5v5M9.5 13h5" />
  {:else if name === 'close'}
    <path d="M6.5 6.5l11 11M17.5 6.5l-11 11" />
  {:else if name === 'more'}
    <circle cx="5.5" cy="12" r="1" fill="currentColor" /><circle cx="12" cy="12" r="1" fill="currentColor" /><circle cx="18.5" cy="12" r="1" fill="currentColor" />
  {/if}
</svg>
