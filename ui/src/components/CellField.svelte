<script lang="ts">
  import type { HTMLTextareaAttributes } from 'svelte/elements';

  /**
   * 表の、選んでいるセルに重ねておく入力欄。idle の間は見えないが、いつもキーボードを受けている。
   * 打ち始めてから欄を作ると、1 文字目が二重に入り、日本語の変換も始まらない。
   */
  interface Props extends Omit<HTMLTextareaAttributes, 'value' | 'class' | 'style' | 'title' | 'oninput'> {
    value: string;
    idle: boolean;
    onInput: (value: string) => void;
  }
  let { value, idle, onInput, ...rest }: Props = $props();
  let field = $state<HTMLTextAreaElement>();
  /** フォーカスと、見える所へ送るのに使う */
  export const element = () => field;
</script>

<textarea bind:this={field} {value} class={{ idle }} rows="1" autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck={false} oninput={() => onInput(field!.value)} {...rest}></textarea>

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
    /* 見えていない所へ移ったら、表の見出しと行の番号に隠れない所まで送る */
    scroll-margin-block: 26px 0;
    scroll-margin-inline: 60px 0;
  }

  .idle {
    opacity: 0;
    pointer-events: none;
  }
</style>
