<script lang="ts">
  import type { Snippet } from 'svelte';
  import IconButton from './IconButton.svelte';

  /** 行の右端に置く、ファイルを選ぶ欄。value は選んだものの名前（無ければ空）で、選んでいる間だけ、外すボタンを枠の中に出す。children は、名前の前に出す見本。 */
  interface Props {
    label: string;
    value: string;
    placeholder: string;
    chooseLabel: string;
    clearLabel: string;
    onchoose: () => void;
    onclear: () => void;
    children?: Snippet;
  }
  let { label, value, placeholder, chooseLabel, clearLabel, onchoose, onclear, children }: Props = $props();
</script>

<div>
  <span class="box">
    {@render children?.()}
    <input type="text" readonly aria-label={label} {value} {placeholder} />
    {#if value}<IconButton icon="close" label={clearLabel} size={12} onclick={onclear} />{/if}
  </span>
  <span class="choose"><IconButton icon="folder" label={chooseLabel} onclick={onchoose} /></span>
</div>

<style>
  /* 全体の幅は、ValueField とそろえる */
  div {
    display: flex;
    gap: var(--space-2);
    width: 200px;
    max-width: 100%;
  }

  span {
    display: flex;
    align-items: center;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    background: var(--bg);
  }

  .box {
    flex: 1;
    min-width: 0;
    padding-inline-start: 2px;
  }

  /* 見本が無いときは、ほかの欄と同じ余白 */
  .box:has(> input:first-child) {
    padding-inline-start: var(--space-2);
  }

  .box:focus-within {
    border-color: var(--focus);
  }

  .choose {
    flex: none;
  }

  input {
    flex: 1;
    min-width: 0;
    padding: 0;
    border: 0;
    outline: none;
    background: none;
    color: inherit;
    font: inherit;
    font-size: var(--text-m);
    text-overflow: ellipsis;
  }

  input::placeholder {
    color: var(--muted);
    opacity: 0.7;
  }
</style>
