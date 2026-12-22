<script lang="ts">
  import type { HTMLButtonAttributes } from 'svelte/elements';
  import Icon, { type IconName } from './Icon.svelte';

  /** 文字の入ったボタン。primary は、その画面でいちばん押してほしい 1 つにだけ使う。wide は幅いっぱい。 */
  interface Props extends Omit<HTMLButtonAttributes, 'children' | 'class' | 'style'> {
    label: string;
    icon?: IconName;
    primary?: boolean;
    size?: 'normal' | 'small' | 'wide';
  }
  let { label, icon, primary = false, size = 'normal', type = 'button', ...rest }: Props = $props();
</script>

<button {type} class={[size, { primary }]} {...rest}>
  {#if icon}<Icon name={icon} size={14} />{/if}{label}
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
</style>
