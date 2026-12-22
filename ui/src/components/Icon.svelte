<script lang="ts">
  import { icons, type IconName } from './icons.ts';

  /** 線画のアイコン。絵は icons.ts の表にある。 */
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
  <path d={icons[name]} />
</svg>
