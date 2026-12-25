<script lang="ts">
  import Icon from './Icon.svelte';
  import type { IconName } from './icons.ts';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 絵と数だけのボタンで開くメニュー。数が 0 なら、絵だけ。onOpen は、開くとき（中身を調べるため）。 */
  let { icon, count, label, items, disabled = false, onOpen }: { icon: IconName; count: number; label: string; items: MenuItem[]; disabled?: boolean; onOpen: () => void } = $props();
  const id = $props.id();
</script>

<button type="button" class={{ some: count }} popovertarget={id} aria-haspopup="menu" aria-label={label} data-tooltip={label} {disabled} onpointerdowncapture={(event) => event.preventDefault()} onpointerdown={onOpen} onkeydown={onOpen}>
  <Icon name={icon} size={14} />{#if count}{count}{/if}
</button>
<MenuList {id} {label} {items} />

<style>
  button {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    height: 24px;
    padding-inline: 6px;
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-s);
    font-variant-numeric: tabular-nums;
  }

  .some {
    color: var(--accent);
  }

  button:hover:enabled {
    background: var(--raised);
  }
</style>
