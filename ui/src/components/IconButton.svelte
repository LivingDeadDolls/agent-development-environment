<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons.ts';

  /** 絵だけのボタン。label は読み上げの名前で、乗せたときの説明にもなる。 */
  interface Props extends Omit<HTMLButtonAttributes, 'children' | 'class' | 'style' | 'title' | 'aria-label'> {
    icon: IconName;
    label: string;
    size?: number;
  }
  let { icon, label, size = 14, ...rest }: Props = $props();
</script>

<!-- 押しても、使っていた所からキーボードを奪わない（WebKit は、ボタンを押すとフォーカスを外す）。
     mousedown ではなく pointerdown を capture で止める: 押せないボタンには mousedown が届かず、フォーカスだけが外れる -->
<button type="button" aria-label={label} data-tooltip={label} onpointerdowncapture={(event) => event.preventDefault()} {...rest}><Icon name={icon} {size} /></button>

<style>
  button {
    display: grid;
    flex: none;
    place-items: center;
    min-width: 24px;
    min-height: 24px;
    border-radius: var(--radius-s);
    color: var(--muted);
  }

  button[aria-pressed='true'],
  button:hover:enabled {
    background: var(--raised);
    color: var(--fg);
  }
</style>
