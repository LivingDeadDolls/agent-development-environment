<script lang="ts" generics="T">
  import Icon from './Icon.svelte';
  import ItemIcon, { type Picture } from './ItemIcon.svelte';
  import MenuList from './MenuList.svelte';

  /** 見出しの付いた、1 つを選ぶ欄。inline は、見出しを出さずに行の右端に置く小さなもの（label は読み上げの名前）。選べるものが、今の値だけなら、押せない。 */
  let { label, value = $bindable(), options, inline = false, disabled = false }: { label: string; value: T; options: { value: T; label: string; detail?: string; icon?: Picture }[]; inline?: boolean; disabled?: boolean } = $props();
  const id = $props.id();
  /** 一覧を開いたときの選択肢。開いている間に替わっても（後から調べて届くなど）、押す行をずらさない */
  let opened = $state.raw<typeof options | null>(null);
  const chosen = $derived(options.find((option) => option.value === value));
  const alone = $derived(options.length === 1 && !!chosen);

  function onkeydown(event: KeyboardEvent & { currentTarget: HTMLButtonElement }) {
    if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
    event.preventDefault();
    (event.currentTarget.popoverTargetElement as HTMLElement).showPopover();
  }
</script>

<div class={{ inline }} onbeforetogglecapture={({ newState }) => (opened = newState === 'open' ? options : null)}>
  <span id="{id}-label" hidden={inline}>{label}</span>
  <!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
  <button type="button" id="{id}-button" disabled={disabled || alone} tabindex="0" popovertarget={id} aria-haspopup="listbox" aria-labelledby="{id}-label {id}-button" {onkeydown}>
    {#if chosen?.icon}<ItemIcon icon={chosen.icon} />{/if}
    <span class="value">{chosen?.label}</span>
    <Icon name="chevron-down" size={14} />
  </button>
  <MenuList {id} {label} choice items={(opened ?? options).map((option) => ({ label: option.label, detail: option.detail, icon: option.icon, selected: option.value === value, onclick: () => (value = option.value) }))} />
</div>

<style>
  div {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  /* 決めておかないと、英字だけの欄が低くなり、横に並べた欄とずれる */
  span {
    color: var(--muted);
    font-size: var(--text-s);
    line-height: 1.5;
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
    border-color: var(--focus);
  }

  .inline {
    min-width: 0;
  }

  /* ValueField とそろえる */
  .inline button {
    box-sizing: border-box;
    width: 200px;
    max-width: 100%;
    padding: var(--space-1) var(--space-2);
  }

  .inline .value {
    font-size: var(--text-m);
    line-height: normal;
  }

  .value {
    flex: 1;
    overflow: hidden;
    color: var(--fg);
    font-size: var(--text-xl);
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
