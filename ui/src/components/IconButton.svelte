<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon, { type IconName } from './Icon.svelte';

  /** 絵だけのボタン。label は読み上げの名前で、乗せたときの説明にもなる（別の説明を出すなら hint）。 */
  interface Props extends Omit<HTMLButtonAttributes, 'children' | 'class' | 'style' | 'title' | 'aria-label'> {
    icon: IconName;
    label: string;
    hint?: string;
    size?: number;
  }
  let { icon, label, hint = label, size = 14, ...rest }: Props = $props();
</script>

<button type="button" aria-label={label} title={hint} {...rest}><Icon name={icon} {size} /></button>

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

  button:hover:enabled {
    background: var(--raised);
    color: var(--fg);
  }
</style>
