<script lang="ts">
  import Icon from './Icon.svelte';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 今の値だけを見せる、小さな選ぶボタン。押すと一覧が開く。label は何の値かで、読み上げと、乗せたときの説明に使う。 */
  let { label, value, image = null, items, disabled = false }: { label: string; value: string; image?: string | null; items: MenuItem[]; disabled?: boolean } = $props();
  const id = $props.id();
</script>

<!-- 押しても、入力欄からキーボードを奪わない（閉じたときに、そこへ戻す） -->
<button type="button" {disabled} popovertarget={id} aria-haspopup="menu" aria-label="{label} {value}" data-tooltip={label} onpointerdowncapture={(event) => event.preventDefault()}>
  {#if image}<img src={image} alt="" width="13" height="13" />{/if}
  <span>{value}</span>
  <Icon name="chevron-down" size={11} />
</button>
<MenuList {id} {label} {items} />

<style>
  button {
    display: flex;
    flex: none;
    gap: var(--space-1);
    align-items: center;
    max-width: 200px;
    height: 24px;
    padding-inline: var(--space-2);
    border-radius: var(--radius-s);
    color: var(--muted);
    font-size: var(--text-s);
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  button:hover:enabled {
    background: var(--raised);
    color: var(--fg);
  }

  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
