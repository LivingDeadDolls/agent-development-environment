<script lang="ts">
  import IconButton from './IconButton.svelte';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 「⋯」を押すと開くメニュー。 */
  let { label, items }: { label: string; items: MenuItem[] } = $props();
  const id = $props.id();
</script>

<IconButton icon="more" {label} popovertarget={id} aria-haspopup="menu" />
<MenuList {id} {label} {items} />
