<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons.ts';

  /** 見出しの付いた 1 行の入力欄。 */
  interface Props extends Omit<HTMLInputAttributes, 'id' | 'class' | 'style' | 'title'> {
    label: string;
    value: string;
    /** 欄の中の左端に出す */
    icon?: IconName;
  }
  let { label, value = $bindable(), icon, ...rest }: Props = $props();
  const id = $props.id();
</script>

<div>
  <label for={id}>{label}</label>
  <!-- 打ったとおりに入れる（macOS は、先頭を大文字にしたり綴りを直したりする） -->
  <span class="box">
    {#if icon}<Icon name={icon} size={14} />{/if}<input {id} bind:value autocomplete="off" autocapitalize="off" autocorrect="off" spellcheck={false} {...rest} />
  </span>
</div>

<style>
  div {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  /* 横に広げない。広げると、見出しの右の余白を押しても、欄に入る */
  label {
    align-self: flex-start;
    color: var(--muted);
    font-size: var(--text-s);
    line-height: 1.5;
  }

  .box {
    position: relative;
    display: grid;
    color: var(--muted);
  }

  .box > :global(svg) {
    position: absolute;
    top: 50%;
    left: var(--space-3);
    translate: 0 -50%;
    pointer-events: none;
  }

  .box > :global(svg + input) {
    padding-inline-start: calc(2 * var(--space-3) + 10px);
  }

  input {
    padding: 6px var(--space-3);
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    outline: none;
    background: var(--bg);
    color: var(--fg);
    font: inherit;
    font-size: var(--text-xl);
    line-height: 1.5;
  }

  input:focus {
    border-color: var(--focus);
  }

  .box:has(:disabled) {
    opacity: 0.4;
  }
</style>
