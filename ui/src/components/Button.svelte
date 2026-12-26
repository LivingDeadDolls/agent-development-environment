<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon from './Icon.svelte';
  import type { IconName } from './icons.ts';

  /** 文字の入ったボタン。primary は、その画面でいちばん押してほしい 1 つにだけ使う。danger は、元に戻せない操作に使う。tiny は、見出しの行に添えるもの。wide は幅いっぱい。 */
  interface Props extends Omit<HTMLButtonAttributes, 'children' | 'class' | 'style' | 'title'> {
    label: string;
    icon?: IconName;
    primary?: boolean;
    danger?: boolean;
    size?: 'normal' | 'small' | 'tiny' | 'wide';
  }
  let { label, icon, primary = false, danger = false, size = 'normal', type = 'button', ...rest }: Props = $props();
</script>

<!-- tabindex: 書かないと、WebKit は Tab でボタンに止まらない -->
<button {type} tabindex={0} class={[size, { primary, danger }]} {...rest}>
  {#if icon}<Icon name={icon} size={size === 'tiny' ? 12 : 14} />{/if}{label}
</button>

<style>
  button {
    display: flex;
    flex: none;
    gap: 6px;
    align-items: center;
    justify-content: center;
    border: 1px solid var(--line);
    border-radius: var(--radius-m);
    font-size: var(--text-m);
  }

  button:hover:enabled {
    background: var(--raised);
  }

  .normal {
    padding: 6px var(--space-3);
  }

  .small {
    padding: 2px var(--space-2);
  }

  .tiny {
    gap: var(--space-1);
    padding: 0 6px;
    border-radius: var(--radius-s);
    font-size: var(--text-s);
    line-height: 1.6;
  }

  .wide {
    width: 100%;
    padding: var(--space-2);
  }

  .primary,
  .primary:hover:enabled {
    border-color: transparent;
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
  }

  .danger,
  .danger:hover:enabled {
    border-color: transparent;
    background: var(--err);
    color: var(--bg);
    font-weight: 600;
  }
</style>
