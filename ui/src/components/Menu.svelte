<script lang="ts">
  import IconButton from './IconButton.svelte';
  import type { IconName } from './icons.ts';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 「⋯」（か、渡したアイコン）を押すと開くメニュー。onopen は、開くときに呼ばれる。 */
  let { label, items, icon = 'more', size, onopen }: { label: string; items: MenuItem[]; icon?: IconName; size?: number; onopen?: () => void } = $props();
  const id = $props.id();
</script>

<IconButton {icon} {label} {size} popovertarget={id} aria-haspopup="menu" />
<MenuList {id} {label} {items} {onopen} />
