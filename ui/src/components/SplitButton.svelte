<script lang="ts">
  import Icon from './Icon.svelte';
  import MenuList, { type MenuItem } from './MenuList.svelte';

  /** 幅いっぱいの、その画面でいちばん押してほしいボタンと、ほかのやり方を選ぶメニュー（more は、その名前）。 */
  let { label, disabled = false, onclick, more, items }: { label: string; disabled?: boolean; onclick: () => void; more: string; items: MenuItem[] } = $props();
  const id = $props.id();
</script>

<div>
  <!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
  <button type="button" tabindex={0} class="main" {disabled} {onclick}>{label}</button>
  <button type="button" tabindex={0} popovertarget={id} aria-haspopup="menu" aria-label={more} data-tooltip={more}><Icon name="chevron-down" size={12} /></button>
  <MenuList {id} label={more} {items} />
</div>

<style>
  div {
    display: flex;
    gap: 1px;
  }

  button {
    padding: var(--space-2);
    border-radius: 0 var(--radius-m) var(--radius-m) 0;
    background: var(--accent);
    color: var(--on-accent);
  }

  .main {
    flex: 1;
    min-width: 0;
    border-radius: var(--radius-m) 0 0 var(--radius-m);
    font-size: var(--text-m);
    font-weight: 600;
  }

  button:focus-visible {
    outline: 2px solid var(--focus);
    outline-offset: 1px;
  }
</style>
