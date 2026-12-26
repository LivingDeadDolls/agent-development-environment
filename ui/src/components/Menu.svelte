<script lang="ts">
  import IconButton from './IconButton.svelte';
  import type { IconName } from './icons.ts';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 「⋯」（か、渡したアイコン）を押すと開くメニュー。onopen は、開くときに呼ばれる。 */
  let { label, items, icon = 'more', size, onopen }: { label: string; items: MenuItem[]; icon?: IconName; size?: number; onopen?: () => void } = $props();
  const id = $props.id();
  /** 開いたときのメニュー。開いている間に調べ直したものが届いても、行が増えたり減ったりするなら、押す行をずらさないために替えない */
  let opened = $state.raw<MenuItem[]>([]);
  const lines = (items: MenuItem[]): unknown => items.map(({ label, more, submenu }) => [label, more && lines(more.items), submenu && lines(submenu)]);
  const steady = $derived(!opened.length || JSON.stringify(lines(opened)) === JSON.stringify(lines(items)) ? items : opened);
</script>

<IconButton {icon} {label} {size} popovertarget={id} aria-haspopup="menu" />
<MenuList
  {id}
  {label}
  items={steady}
  onopen={() => {
    opened = items;
    onopen?.();
  }}
/>
