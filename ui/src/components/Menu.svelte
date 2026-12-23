<script lang="ts">
  import IconButton from './IconButton.svelte';
  import type { IconName } from './icons.ts';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 「⋯」（か、渡したアイコン）を押すと開くメニュー。 */
  let { label, items, icon = 'more' }: { label: string; items: MenuItem[]; icon?: IconName } = $props();
  const id = $props.id();
</script>

<IconButton {icon} {label} popovertarget={id} aria-haspopup="menu" />
<MenuList {id} {label} {items} />
