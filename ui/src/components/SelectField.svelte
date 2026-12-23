<script lang="ts" generics="T">
  import Icon from './Icon.svelte';
  import MenuList from './MenuList.svelte';

  /** 見出しの付いた、1 つを選ぶ欄。 */
  let { label, value = $bindable(), options }: { label: string; value: T; options: { value: T; label: string }[] } = $props();
  const id = $props.id();

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLButtonElement }) {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    (event.currentTarget.popoverTargetElement as HTMLElement).showPopover();
  }
</script>

<div>
  <span id="{id}-label">{label}</span>
  <!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
  <button type="button" id="{id}-button" tabindex="0" popovertarget={id} aria-haspopup="listbox" aria-labelledby="{id}-label {id}-button" {onkeydown}>
    <span class="value">{options.find((option) => option.value === value)?.label}</span>
    <Icon name="chevron-down" size={14} />
  </button>
  <MenuList {id} {label} choice items={options.map((option) => ({ label: option.label, selected: option.value === value, onclick: () => (value = option.value) }))} />
</div>

<style>
  div {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  span {
    color: var(--muted);
    font-size: var(--text-s);
  }

  button {
    display: flex;
    gap: var(--space-2);
    align-items: center;
    justify-content: space-between;
    padding: 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    outline: none;
    background: var(--bg);
    color: var(--muted);
    text-align: start;
  }

  button:focus {
    border-color: var(--accent);
  }

  .value {
    overflow: hidden;
    color: var(--fg);
    font-size: var(--text-xl);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
