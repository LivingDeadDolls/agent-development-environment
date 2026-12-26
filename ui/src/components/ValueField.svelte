<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  /** 行の右端に置く、小さな入力欄。label は読み上げの名前。code は、シェルで動かす文字を打つ、幅いっぱいの欄（見た目は CodeBlock と同じ）。打ち終えると commit が呼ばれ、終わったら、そのときの value に合わせ直す（直されることがある）。 */
  interface Props extends Omit<HTMLInputAttributes, 'class' | 'style' | 'title' | 'aria-label' | 'value' | 'onchange'> {
    label: string;
    value: string | number;
    unit?: string;
    code?: boolean;
    commit: (text: string) => Promise<void>;
  }
  let { label, value, unit, code = false, commit, type = 'text', placeholder, ...rest }: Props = $props();
  /** 数だけの欄は狭くする。placeholder が文（「全体の設定に従う（…）」など）なら、狭いと読めない */
  const narrow = $derived(type === 'number' && !/\D/.test(placeholder ?? ''));
  /** 保存を待っている数。待つ間に変えた続きを、前の値に戻さない */
  let waiting = $state(0);
  let typed = $state('');

  async function onchange({ currentTarget: input }: Event & { currentTarget: HTMLInputElement }) {
    waiting++;
    typed = input.value;
    await commit(typed);
    if (!--waiting) input.value = String(value);
  }
</script>

<!-- 打ったとおりに入れる（macOS は、先頭を大文字にしたり綴りを直したりする） -->
<input {type} class={{ code, narrow }} {placeholder} aria-label={label} value={waiting ? typed : value} {onchange} autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck={false} {...rest} />
{#if unit}<span>{unit}</span>{/if}

<style>
  input {
    box-sizing: border-box;
    width: 200px;
    max-width: 100%;
    padding: var(--space-1) var(--space-2);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    outline: none;
    background: var(--bg);
    color: inherit;
    font: inherit;
    font-size: var(--text-m);
  }

  .code {
    width: 100%;
    padding: var(--space-2) var(--space-3);
    font-family: ui-monospace, Menlo, monospace;
  }

  /* 入力済みに見えないように（WebKit の既定は、文字とほとんど同じ明るさ） */
  input::placeholder {
    color: var(--muted);
    opacity: 0.7;
  }

  [type='number'] {
    text-align: end;
  }

  .narrow {
    width: 72px;
  }


  input:disabled {
    opacity: 0.4;
  }

  input:focus {
    border-color: var(--focus);
  }

  span {
    margin-inline-start: 6px;
    color: var(--muted);
    font-size: var(--text-m);
  }
</style>
