<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  /** 1 行の検索欄。label は読み上げの名前で、空のときに薄く出す文字にもなる。 */
  interface Props extends Omit<HTMLInputAttributes, 'class' | 'style' | 'title'> {
    label: string;
    value: string;
  }
  let { label, value = $bindable(), onkeydown, ...rest }: Props = $props();

  /** WebKit は、検索欄の Escape を、空のときも自分で使い、ダイアログに渡さない。空なら、ここで閉じる */
  function onkey(event: KeyboardEvent & { currentTarget: EventTarget & HTMLInputElement }) {
    const empty = !value;
    onkeydown?.(event);
    if (event.key !== 'Escape' || !empty || event.defaultPrevented || event.isComposing || event.keyCode === 229) return;
    event.currentTarget.closest('dialog')?.close();
  }
</script>

<input type="search" bind:value placeholder={label} aria-label={label} autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck={false} {...rest} onkeydown={onkey} />

<style>
  input {
    flex: 1;
    min-width: 0;
    padding: var(--space-1) 10px;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    outline: none;
    appearance: none;
    background: var(--panel);
    color: inherit;
    font: inherit;
    font-size: var(--text-m);
    line-height: 16px;
  }

  input:focus {
    border-color: var(--focus);
  }
</style>
