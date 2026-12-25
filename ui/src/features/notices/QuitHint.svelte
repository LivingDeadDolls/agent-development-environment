<script lang="ts">
  import { onMount } from 'svelte';
  import { getHost, getTranslate } from '../../app/context.ts';

  /** 「もう一度 ⌘Q を押すと終了します」。待つ時間は、apps/desktop/src/keys.rs の QUIT_AGAIN と同じ。 */
  const STAY = 2000;
  const t = getTranslate();
  const host = getHost();
  let hint: HTMLDivElement;
  onMount(() => {
    let timer = 0;
    return host.onMenu((command) => {
      if (command !== 'quit-again') return;
      clearTimeout(timer);
      timer = window.setTimeout(() => hint.hidePopover(), STAY);
      // 開いているダイアログより手前に出す
      hint.hidePopover();
      hint.showPopover();
    });
  });
</script>

<div bind:this={hint} popover="manual" role="status">{t('quit-again')}</div>

<style>
  div {
    inset: auto auto 25% 50%;
    margin: 0;
    padding: var(--space-3) var(--space-4);
    border: 1px solid var(--tip-line);
    border-radius: var(--radius-l);
    background: var(--tip);
    box-shadow: var(--shadow-float);
    color: var(--on-tip);
    font-size: var(--text-xl);
    pointer-events: none;
    translate: -50% 0;
  }
</style>
