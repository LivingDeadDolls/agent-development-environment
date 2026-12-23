<script lang="ts">
  import IconButton from './IconButton.svelte';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 「⋯」を押すと開くメニュー。 */
  let { label, items }: { label: string; items: MenuItem[] } = $props();
  const id = $props.id();
</script>

<!-- 押しても、使っていた所からキーボードを奪わない（WebKit は、ボタンを押すとフォーカスを外す。閉じたときに戻す先が無くなる） -->
<IconButton icon="more" {label} popovertarget={id} aria-haspopup="menu" onmousedown={(event) => event.preventDefault()} />
<MenuList {id} {label} {items} />
