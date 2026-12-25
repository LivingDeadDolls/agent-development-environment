<script lang="ts">
  import type { HTMLTextareaAttributes } from 'svelte/elements';

  /** 何行でも書ける入力欄。書いた分だけ伸びる（高さの上限は、置く側が決める）。枠は無い。label は読み上げの名前。 */
  interface Props extends Omit<HTMLTextareaAttributes, 'class' | 'style' | 'title' | 'aria-label' | 'value'> {
    label: string;
    value: string;
  }
  let { label, value = $bindable(), ...rest }: Props = $props();
  let area: HTMLTextAreaElement;

  export const focus = () => area.focus();
  /** カーソルのある所。文字を選んでいれば null */
  export const caret = () => (area.selectionStart === area.selectionEnd ? area.selectionStart : null);
  /** 折り返しも含めて、1 行に収まっている */
  export const isOneLine = () => area.scrollHeight < 1.5 * parseFloat(getComputedStyle(area).lineHeight);
  /** 選んでいる所か、カーソルの所に入れる。⌘Z で元に戻せる */
  export function insert(text: string) {
    area.focus();
    document.execCommand('insertText', false, text);
  }
  /** from から to までを text に替え、カーソルをその後ろに置く。⌘Z で元に戻せる */
  export function replace(from: number, to: number, text: string) {
    area.focus();
    area.setSelectionRange(from, to);
    document.execCommand('insertText', false, text);
  }

  // field-sizing の無い WebKit（macOS 26 より前）では、中身に合わせて、高さを付け直す
  $effect(() => {
    void value;
    if (CSS.supports('field-sizing', 'content')) return;
    area.style.height = 'auto';
    area.style.height = `${area.scrollHeight}px`;
  });
</script>

<!-- 打ったとおりに入れる（macOS は、先頭を大文字にしたり綴りを直したりする） -->
<textarea bind:this={area} bind:value aria-label={label} rows="1" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck={false} {...rest}></textarea>

<style>
  textarea {
    field-sizing: content;
    display: block;
    box-sizing: border-box;
    width: 100%;
    min-height: 1lh;
    max-height: inherit;
    padding: 0;
    border: 0;
    outline: none;
    background: none;
    color: inherit;
    font: inherit;
    line-height: 1.6;
    resize: none;
  }

  textarea::placeholder {
    color: var(--muted);
    opacity: 0.7;
  }
</style>
