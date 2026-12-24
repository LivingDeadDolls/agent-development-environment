<script lang="ts">
  import { getTranslate } from '../../app/context.ts';
  import IconButton from '../../components/IconButton.svelte';

  /** 操作 1 つと、今のキー。行のどこを押しても、キーを変えられる。 */
  interface Props {
    title: string;
    /** 探して見せるときの名前（items.ts の Place） */
    item: string;
    keys: string | null;
    /** 標準に戻せる */
    changed: boolean;
    /** 新しいキーを待っている */
    waiting: boolean;
    error: string | null;
    onChange: () => void;
    /** 待っている間に、ほかの所へ移った */
    onLeave: () => void;
    onClear: () => void;
    onReset: () => void;
  }
  let { title, item, keys, changed, waiting, error, onChange, onLeave, onClear, onReset }: Props = $props();
  const t = getTranslate();
  const id = $props.id();

  /** 押しただけではフォーカスが入らず（WebKit）、ほかの所へ移ったことも分からない */
  function onclick({ currentTarget }: MouseEvent & { currentTarget: HTMLButtonElement }) {
    currentTarget.focus();
    onChange();
  }
</script>

<div class="row" data-item={item}>
  <!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
  <button type="button" tabindex="0" aria-labelledby="{id}-title {id}-keys" {onclick} onblur={() => waiting && onLeave()}><b id="{id}-title">{title}</b></button>
  <div class="tools">
    {#if keys}<span class="clear"><IconButton icon="close" label={t('settings-shortcut-clear', { title })} onclick={onClear} /></span>{/if}
    {#if changed}<IconButton icon="rotate-left" label={t('settings-shortcut-reset', { title })} onclick={onReset} />{/if}
  </div>
  {#if waiting}<span id="{id}-keys" class="keys waiting">{t('settings-shortcut-press')}</span>
  {:else if keys}<kbd id="{id}-keys" class="keys">{keys}</kbd>
  {:else}<span id="{id}-keys" class="none">{t('settings-shortcut-none')}</span>{/if}
  {#if error}<p role="alert">{error}</p>{/if}
</div>

<style>
  .row {
    position: relative;
    display: flex;
    flex-wrap: wrap;
    gap: 0 var(--space-2);
    align-items: center;
    padding: var(--space-2) var(--space-4);
  }

  .row:hover {
    background: color-mix(in srgb, var(--raised) 50%, transparent);
  }

  button {
    flex: 1;
    min-width: 0;
    /* キーの無い行も、同じ高さにする */
    min-height: 24px;
    text-align: start;
  }

  /* 行のどこを押しても、このボタンになる */
  button::after {
    position: absolute;
    inset: 0;
    content: '';
  }

  button:focus-visible {
    outline: none;
  }

  button:focus-visible::after {
    border-radius: var(--radius-l);
    outline: 2px solid var(--focus);
    outline-offset: -2px;
  }

  b {
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  /* 行を押す範囲より前に出す */
  .tools {
    position: relative;
    z-index: 1;
    display: flex;
  }

  /* どの行にもあるので、使うときだけ見せる */
  .clear {
    opacity: 0;
  }

  .row:is(:hover, :focus-within) .clear {
    opacity: 1;
  }

  .keys {
    padding: 2px var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-s);
    background: var(--raised);
    font: inherit;
    font-size: var(--text-m);
  }

  .waiting {
    border-color: var(--focus);
    background: var(--bg);
    color: var(--muted);
  }

  .none {
    color: var(--muted);
    font-size: var(--text-m);
  }

  p {
    flex-basis: 100%;
    margin: 2px 0 0;
    color: var(--err);
    font-size: var(--text-m);
    line-height: 1.5;
  }
</style>
