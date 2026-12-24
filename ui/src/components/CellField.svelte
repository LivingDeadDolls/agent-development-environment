<script lang="ts">
  import { onMount, untrack } from 'svelte';

  /** 表のセルの中の入力欄。置くと、すぐに打てる。Enter と Tab で決めて次のセルへ、Escape でやめる。ほかの所を押すと、決める。 */
  let { value, label, select, onDone }: { value: string; label: string; select: boolean; onDone: (value: string | null, down?: number, right?: number) => void } = $props();
  let text = $state(untrack(() => value));
  let field: HTMLTextAreaElement;
  /** 2 度は知らせない（閉じるときにも、フォーカスが外れる） */
  let over = false;
  onMount(() => {
    field.focus();
    if (select) field.select();
    else field.setSelectionRange(text.length, text.length);
  });
  function done(...args: Parameters<typeof onDone>) {
    if (over) return;
    over = true;
    onDone(...args);
  }
  function onkeydown(event: KeyboardEvent) {
    // 日本語の変換を確定する Enter では、決めない
    if (event.isComposing || event.keyCode === 229) return;
    // ⌥Enter は、セルの中の改行
    if (event.key === 'Enter' && !event.altKey) done(text, event.shiftKey ? -1 : 1);
    else if (event.key === 'Tab') done(text, 0, event.shiftKey ? -1 : 1);
    else if (event.key === 'Escape') done(null);
    else return event.stopPropagation();
    event.preventDefault();
    event.stopPropagation();
  }
</script>

<textarea bind:this={field} bind:value={text} rows="1" aria-label={label} autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck={false} {onkeydown} onblur={() => done(text)}></textarea>

<style>
  textarea {
    box-sizing: border-box;
    width: 100%;
    height: 100%;
    padding: 5px var(--space-2);
    border: 0;
    outline: 2px solid var(--focus);
    outline-offset: -2px;
    background: var(--bg);
    color: inherit;
    font: inherit;
    line-height: 16px;
    resize: none;
    white-space: pre;
  }
</style>
