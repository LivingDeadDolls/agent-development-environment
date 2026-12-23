<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';

  /** 見出しの付いた 1 行の入力欄。 */
  interface Props extends Omit<HTMLInputAttributes, 'id' | 'class' | 'style' | 'title'> {
    label: string;
    value: string;
  }
  let { label, value = $bindable(), ...rest }: Props = $props();
  const id = $props.id();
</script>

<div>
  <label for={id}>{label}</label>
  <!-- 打ったとおりに入れる（macOS は、先頭を大文字にしたり綴りを直したりする） -->
  <input {id} bind:value autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck={false} {...rest} />
</div>

<style>
  div {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  label {
    color: var(--muted);
    font-size: var(--text-s);
  }

  input {
    padding: 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    outline: none;
    background: var(--bg);
    color: inherit;
    font: inherit;
    font-size: var(--text-xl);
  }

  input:focus {
    border-color: var(--accent);
  }
</style>
