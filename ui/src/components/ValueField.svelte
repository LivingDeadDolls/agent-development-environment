<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  /** 行の右端に置く、小さな入力欄。label は読み上げの名前。code は、シェルで動かす文字を打つ、幅いっぱいの欄（見た目は CodeBlock と同じ）。打ち終えると commit が呼ばれ、終わったら、そのときの value に合わせ直す（直されることがある）。 */
  interface Props extends Omit<HTMLInputAttributes, 'class' | 'style' | 'title' | 'aria-label' | 'value' | 'onchange' | 'oninput' | 'onblur'> {
    label: string;
    value: string | number;
    unit?: string;
    code?: boolean;
    commit: (text: string) => Promise<void>;
  }
  let { label, value, unit, code = false, commit, type = 'text', ...rest }: Props = $props();
  /** 保存を待つ間に打った続きは、次の change が届く前から守る */
  let waiting = 0;
  let editing = false;
  let typed = $state<string | null>(null);

  function oninput({ currentTarget }: Event & { currentTarget: HTMLInputElement }) {
    editing = true;
    typed = currentTarget.value;
  }
  function onblur() {
    // 打ち直して元の値に戻したときは、change が来ない
    editing = false;
    if (!waiting) typed = null;
  }
  async function onchange({ currentTarget: input }: Event & { currentTarget: HTMLInputElement }) {
    editing = false;
    waiting++;
    typed = input.value;
    try {
      await commit(typed);
    } finally {
      if (!--waiting && !editing) {
        typed = null;
        input.value = String(value);
      }
    }
  }
</script>

<!-- 打ったとおりに入れる（macOS は、先頭を大文字にしたり綴りを直したりする） -->
<input {type} class={{ code }} aria-label={label} value={typed ?? value} {oninput} {onchange} {onblur} autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck={false} {...rest} />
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

  /* placeholder は文なので、狭いと読めない */
  [type='number']:not([placeholder]) {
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
